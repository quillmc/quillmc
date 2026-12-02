//! Command sender and execution abstractions for Quill.

use crate::types::PlayerRef;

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
    fn execute(&self, sender: &CommandSender, args: &[&str], replies: &mut Vec<String>) -> bool;
    fn tab_complete(&self, _sender: &CommandSender, _args: &[&str]) -> Vec<String> {
        Vec::new()
    }
}
