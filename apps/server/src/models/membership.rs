use std::fmt;

use laravel::db;
use laravel::model::{Joined, join_row, joined};
use laravel::prelude::*;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::{AuditLog, Site, User};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Editor,
}

impl std::str::FromStr for Role {
    type Err = String;

    fn from_str(role: &str) -> Result<Self, Self::Err> {
        match role {
            "owner" => Ok(Self::Owner),
            "editor" => Ok(Self::Editor),
            _ => Err(format!("`{role}` isn't a role: use `owner` or `editor`.")),
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Owner => "owner",
            Self::Editor => "editor",
        })
    }
}

#[join_row(table = "site_user")]
pub struct Membership {
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Why a change to a site's members was refused.
#[derive(Debug, PartialEq)]
pub enum MemberError {
    AlreadyMember,
    NotMember,
    /// It would leave the site without an owner.
    LastOwner,
}

impl fmt::Display for MemberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::AlreadyMember => "They're already a member of the site.",
            Self::NotMember => "They aren't a member of the site.",
            Self::LastOwner => "A site needs an owner. Make someone else an owner first.",
        })
    }
}

impl std::error::Error for MemberError {}

impl Site {
    /// The site's members with their roles, by name.
    pub async fn members(&self) -> laravel::Result<Vec<Joined<User, Membership>>> {
        self.users()
            .joined()
            .query(|users| users.order_by(User::name))
            .get()
            .await
    }

    /// Adds `user` to the site as `role`. The first member always becomes its owner.
    pub async fn add_member(
        &self,
        user: &User,
        role: Role,
        actor: Option<&User>,
    ) -> laravel::Result<Result<Role, MemberError>> {
        db::transaction(async |_| {
            if self.role_of(user).await?.is_some() {
                return Ok(Err(MemberError::AlreadyMember));
            }
            let role = if self.users().count().await? == 0 {
                Role::Owner
            } else {
                role
            };
            self.users().attach((user, joined!(Membership { role }))).await?;
            AuditLog::record(self.id, actor, "member.added", format!("{} ({role})", user.email)).await?;
            Ok(Ok(role))
        })
        .await
    }

    /// Gives `user` a new role, unless that leaves the site without an owner.
    pub async fn change_role(
        &self,
        user: &User,
        role: Role,
        actor: Option<&User>,
    ) -> laravel::Result<Result<(), MemberError>> {
        db::transaction(async |_| {
            let Some(old) = self.role_of(user).await? else {
                return Ok(Err(MemberError::NotMember));
            };
            if old == role {
                return Ok(Ok(()));
            }
            if old == Role::Owner && self.owner_count().await? == 1 {
                return Ok(Err(MemberError::LastOwner));
            }
            self.users().update_join_row(user, joined!(Membership { role })).await?;
            AuditLog::record(
                self.id,
                actor,
                "member.role_changed",
                format!("{}: {old} → {role}", user.email),
            )
            .await?;
            Ok(Ok(()))
        })
        .await
    }

    /// Takes `user` off the site, unless they're its only owner.
    pub async fn remove_member(&self, user: &User, actor: Option<&User>) -> laravel::Result<Result<(), MemberError>> {
        db::transaction(async |_| {
            let Some(role) = self.role_of(user).await? else {
                return Ok(Err(MemberError::NotMember));
            };
            if role == Role::Owner && self.owner_count().await? == 1 {
                return Ok(Err(MemberError::LastOwner));
            }
            self.users().detach(user).await?;
            AuditLog::record(self.id, actor, "member.removed", &user.email).await?;
            Ok(Ok(()))
        })
        .await
    }

    /// The site's earliest owner, who acts for staff commands.
    pub async fn first_owner(&self) -> laravel::Result<Option<User>> {
        self.users()
            .query()
            .filter(Membership::role.eq(Role::Owner))
            .first()
            .await
    }

    async fn owner_count(&self) -> laravel::Result<u64> {
        self.users()
            .query()
            .filter(Membership::role.eq(Role::Owner))
            .count()
            .await
    }
}
