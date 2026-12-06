//! Staff commands for sites and their members, in place of Convex's `staff.ts`. Run them on the
//! server over SSH: a new account needs a password typed at a prompt.

use laravel::console::{Console, PromptError, command};
use laravel::model::create;

use crate::models::{MAX_NAME_LENGTH, Role, Site, User};

/// Create a site with its address, owned by the account with `--owner`.
#[command("site:create")]
pub async fn create_site(
    /// The site's name. Its slug and address are made from it.
    name: String,
    /// The owner's email. An account is made, with prompts, if there's none.
    #[arg(long)]
    owner: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(name) = Site::valid_name(&name) else {
        console.error(format!("A site needs a name of 1 to {MAX_NAME_LENGTH} characters."));
        return Ok(1);
    };
    let Some(owner) = account(&owner, console).await? else {
        return Ok(1);
    };

    let site = Site::create_for(&owner, name, None).await?;

    console.success(format!(
        "Created `{}` at {}, owned by {}.",
        site.slug,
        site.address_hostname(),
        owner.email
    ));
    Ok(0)
}

/// Add an account to a site. Its first member always becomes the owner.
#[command("site:add-member")]
pub async fn add_member(
    /// The site's slug.
    slug: String,
    /// Their email. An account is made, with prompts, if there's none.
    email: String,
    /// `owner` or `editor`.
    #[arg(long, default_value = "editor")]
    role: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let role = match role.as_str() {
        "owner" => Role::Owner,
        "editor" => Role::Editor,
        _ => {
            console.error("The role is `owner` or `editor`.");
            return Ok(1);
        }
    };
    let Some(site) = Site::first_where(Site::slug.eq(&slug)).await? else {
        console.error(format!("There's no site `{slug}`."));
        return Ok(1);
    };
    let Some(user) = account(&email, console).await? else {
        return Ok(1);
    };

    match site.add_member(&user, role, None).await? {
        Ok(role) => {
            console.success(format!("Added {} to `{slug}` as {role}.", user.email));
            Ok(0)
        }
        Err(error) => {
            console.error(error.to_string());
            Ok(1)
        }
    }
}

/// The account with `email`, or a new one made from prompts. `None` when there's none and nobody
/// is there to answer the prompts, as with `-n` or no terminal.
async fn account(email: &str, console: &mut Console) -> laravel::Result<Option<User>> {
    let email = email.trim().to_lowercase();
    if let Some(user) = User::first_where(User::email.eq(&email)).await? {
        return Ok(Some(user));
    }
    console.info(format!("There's no account for {email}, so this makes one."));
    let name = match console.ask("Their name").required(true).await {
        Err(PromptError::NonInteractive(_)) => {
            console.error(format!(
                "There's no account for {email}. Run this in a terminal to make one."
            ));
            return Ok(None);
        }
        name => name?,
    };
    let password = console
        .password("A password for them")
        .required(true)
        .validate(|password: &String| {
            if password.len() >= 8 {
                Ok(())
            } else {
                Err("Use at least eight characters.")
            }
        })
        .await?;

    let user = create!(User {
        name: name.trim(),
        email: &email,
        password: &password,
    })
    .await?;
    Ok(Some(user))
}
