//! Tipos de dominio del contenido.
//! Retains PostStatus and Visibility for import compatibility.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Estado de publicación.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code)] // Retenido para compatibilidad de importación (ver re-export en content/mod.rs).
pub enum PostStatus {
    #[default]
    Draft,
    Published,
    Archived,
}

#[allow(dead_code)] // Retenido para compatibilidad de importación (ver re-export en content/mod.rs).
impl PostStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PostStatus::Draft => "draft",
            PostStatus::Published => "published",
            PostStatus::Archived => "archived",
        }
    }
}

impl fmt::Display for PostStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for PostStatus {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "draft" => Ok(PostStatus::Draft),
            "published" => Ok(PostStatus::Published),
            "archived" => Ok(PostStatus::Archived),
            _ => Err(()),
        }
    }
}

/// Visibilidad.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code)] // Retenido para compatibilidad de importación (ver re-export en content/mod.rs).
pub enum Visibility {
    #[default]
    Public,
    Private,
    Password,
}

#[allow(dead_code)] // Retenido para compatibilidad de importación (ver re-export en content/mod.rs).
impl Visibility {
    pub fn as_str(&self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Private => "private",
            Visibility::Password => "password",
        }
    }
}

impl fmt::Display for Visibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Visibility {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "public" => Ok(Visibility::Public),
            "private" => Ok(Visibility::Private),
            "password" => Ok(Visibility::Password),
            _ => Err(()),
        }
    }
}
