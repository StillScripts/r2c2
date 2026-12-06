use laravel::mail::{self, Mailable, Message};
use laravel::url;

use crate::config::services::Enquiries;
use crate::models::{Enquiry, Form, Page, Site};

/// Resend's inbox for test sends, which gets every enquiry email while test mode is on.
pub const TEST_INBOX: &str = "delivered@resend.dev";

/// Tells a site's members about a new enquiry, in plain text, as Convex's `enquiryEmailText` did.
#[derive(Debug, Clone)]
pub struct NewEnquiry {
    pub enquiry_id: u64,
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
            enquiry_id: enquiry.id,
            subject: format!("New enquiry on {}: {}", site.name, form.name),
            text: lines.join("\n"),
            reply_to,
        }
    }

    /// Queues the email to every member of the site, or to Resend's test inbox in test mode. A
    /// queued email keeps its ID across retries, and Resend takes it as the idempotency key.
    pub async fn queue(site: &Site, form: &Form, enquiry: &Enquiry, page: Option<&Page>) -> laravel::Result<()> {
        let members: Vec<String> = site
            .users()
            .get()
            .await?
            .into_iter()
            .map(|user| user.email.clone())
            .collect();
        if members.is_empty() {
            return Ok(());
        }

        let mut email = Self::new(site, form, enquiry, page);
        if laravel::config().section::<Enquiries>().test_mode() {
            email
                .text
                .push_str(&format!("\n\n(Test mode: for {})", members.join(", ")));
            mail::to(TEST_INBOX).queue(email).await?;
        } else {
            mail::to(members).queue(email).await?;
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
