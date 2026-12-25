//! Command sender and execution abstractions for Quill.

use crate::types::{BlockPos, PlayerRef};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandArg {
    String,
    Integer,
    Float,
    Bool,
    Player,
    Entity,
    #[serde(alias = "pos", alias = "coordinate", alias = "coords")]
    BlockPos,
}

impl CommandArg {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "string" | "str" | "text" => Some(Self::String),
            "int" | "integer" => Some(Self::Integer),
            "float" | "number" | "double" => Some(Self::Float),
            "bool" | "boolean" => Some(Self::Bool),
            "player" => Some(Self::Player),
            "entity" => Some(Self::Entity),
            "pos" | "blockpos" | "block_pos" | "coordinate" | "coords" => Some(Self::BlockPos),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Player => "player",
            Self::Entity => "entity",
            Self::BlockPos => "block_pos",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CommandArgValue {
    String(String),
    Integer(i64),
    Float(f64),
    Bool(bool),
    Player { uuid: String, name: String },
    Entity { id: i32, kind: String },
    BlockPos(BlockPos),
}

impl CommandArgValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Integer(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(v) => Some(*v),
            Self::Integer(v) => Some(*v as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_block_pos(&self) -> Option<BlockPos> {
        match self {
            Self::BlockPos(p) => Some(*p),
            _ => None,
        }
    }

    pub fn player_uuid(&self) -> Option<u128> {
        match self {
            Self::Player { uuid, .. } => uuid.parse().ok(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum CommandSender {
    Player(PlayerRef),
    Console,
}

impl CommandSender {
    pub fn name(&self) -> &str {
        match self {
            Self::Player(p) => &p.name,
            Self::Console => "CONSOLE",
        }
    }

    pub fn is_player(&self) -> bool {
        matches!(self, Self::Player(_))
    }
}

pub trait Command: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str {
        ""
    }
    fn usage(&self) -> &str {
        ""
    }
    fn permission(&self) -> Option<&str> {
        None
    }
    fn permission_message(&self) -> Option<&str> {
        None
    }
    fn plugin_name(&self) -> Option<&str> {
        None
    }
    fn aliases(&self) -> &[String] {
        &[]
    }
    fn args(&self) -> &[CommandArg] {
        &[]
    }
    fn execute(&self, sender: &CommandSender, args: &[&str], replies: &mut Vec<String>) -> bool;
    fn execute_typed(
        &self,
        sender: &CommandSender,
        args: &[&str],
        _parsed: &[CommandArgValue],
        replies: &mut Vec<String>,
    ) -> bool {
        self.execute(sender, args, replies)
    }
    fn tab_complete(&self, _sender: &CommandSender, _args: &[&str]) -> Vec<String> {
        Vec::new()
    }
}
