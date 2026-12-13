use laravel::auth::EmailVerification;
use laravel::mail::{self, Mailable, Message};
use laravel::url;
use serde::Serialize;

use crate::config::services::Resend;
use crate::models::{Enquiry, Form, Page, Site, User};

/// Resend's inbox for test sends, which gets every email while test mode is on.
pub const TEST_INBOX: &str = "delivered@resend.dev";

fn is_test_mode() -> bool {
    laravel::config().section::<Resend>().test_mode
}

/// The link that lets a new member into the Loft, in the Loft's colours.
#[derive(Debug, Clone, Serialize, Mailable)]
#[mail(subject = "Verify your email for the Loft")]
pub struct VerifyYourEmail {
    /// The member's first name, for the greeting.
    pub name: String,
    pub url: String,
}

/// The link that lets a member choose a new password, in the Loft's colours.
#[derive(Debug, Clone, Serialize, Mailable)]
#[mail(subject = "Reset your password for the Loft")]
pub struct ResetYourPassword {
    /// The member's first name, for the greeting.
    pub name: String,
    pub url: String,
}

/// The first word of a member's name, to greet them by.
pub fn first_name(user: &User) -> String {
    user.name.split_whitespace().next().unwrap_or(&user.name).to_owned()
}

/// Queues an email to a member, or to Resend's test inbox in test mode.
pub async fn queue_to_member(user: &User, email: impl Mailable + 'static) -> laravel::Result<()> {
    if is_test_mode() {
        mail::to(TEST_INBOX).queue(email).await
    } else {
        mail::to(user).queue(email).await
    }
}

/// Queues the link that verifies `user`'s email.
pub async fn send_verification_link(verification: &EmailVerification<User>, user: &User) -> laravel::Result<()> {
    let email = VerifyYourEmail {
        name: first_name(user),
        url: verification.url(user)?,
    };
    queue_to_member(user, email).await
}

/// Tells a site's members about a new enquiry, in plain text.
#[derive(Debug, Clone)]
pub struct NewEnquiry {
    pub subject: String,
    pub text: String,
    /// The visitor's address, from the form's first filled-in email field.
    pub reply_to: Option<String>,
}

impl NewEnquiry {
    pub fn new(site: &Site, form: &Form, enquiry: &Enquiry, page: Option<&Page>) -> Self {
        let mut lines = vec![
            format!("New enquiry from the \"{}\" form on {}.", form.name, site.name),
            String::new(),
        ];
        for field in form.fields.iter() {
            if let Some(value) = enquiry.data.get(&field.name) {
                lines.push(format!("{}: {value}", field.name));
            }
        }
        lines.push(String::new());
        if let Some(page) = page {
            lines.push(format!("Page: {}", page.served_path()));
        }
        if let Some(referrer) = &enquiry.referrer {
            lines.push(format!("Referrer: {referrer}"));
        }
        if !enquiry.utm.is_empty() {
            let mut utm: Vec<_> = enquiry.utm.iter().collect();
            utm.sort();
            let campaign: Vec<String> = utm
                .into_iter()
                .map(|(key, value)| format!("{}: {value}", key.trim_start_matches("utm_")))
                .collect();
            lines.push(format!("Campaign: {}", campaign.join(", ")));
        }
        lines.push(format!("Received: {}", enquiry.created_at));
        lines.push(format!(
            "See it in the Loft: {}",
            url::to(&format!("/sites/{}", site.slug))
        ));

        let reply_to = form
            .fields
            .iter()
            .filter(|field| field.kind == "email")
            .filter_map(|field| enquiry.data.get(&field.name).map(|value| value.trim()))
            .find(|value| !value.is_empty())
            .map(str::to_owned);

        Self {
            subject: format!("New enquiry on {}: {}", site.name, form.name),
            text: lines.join("\n"),
            reply_to,
        }
    }

    /// Queues the email to the site's members, or to Resend's test inbox in test mode. A queued
    /// email keeps its ID across retries, and Resend takes it as the idempotency key.
    pub async fn queue_to(mut self, members: Vec<String>) -> laravel::Result<()> {
        if members.is_empty() {
            return Ok(());
        }
        if is_test_mode() {
            self.text
                .push_str(&format!("\n\n(Test mode: for {})", members.join(", ")));
            mail::to(TEST_INBOX).queue(self).await?;
        } else {
            mail::to(members).queue(self).await?;
        }
        Ok(())
    }
}

impl Mailable for NewEnquiry {
    fn build(&self) -> laravel::Result<Message> {
        let message = Message::new().subject(&self.subject).text(&self.text);
        Ok(match &self.reply_to {
            Some(reply_to) => message.reply_to(reply_to.as_str()),
            None => message,
        })
    }
}
