#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ViewBlockchains,
    ManageBlockchains,
    ViewAssets,
    ManageAssets,
    ViewBlocks,
    ViewAddresses,
    ManageAddresses,
    ViewTransactions,
    ViewTransfers,
    ManageAdminUsers,
}

#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub id: i64,
    pub username: String,
    pub role: String,
}

impl CurrentUser {
    pub fn allows(&self, action: Action) -> bool {
        match self.role.as_str() {
            "admin" => true,
            "operator" => matches!(
                action,
                Action::ViewBlockchains
                    | Action::ViewAssets
                    | Action::ViewBlocks
                    | Action::ViewAddresses
                    | Action::ViewTransactions
                    | Action::ViewTransfers
            ),
            "viewer" => matches!(
                action,
                Action::ViewBlocks | Action::ViewTransactions | Action::ViewTransfers
            ),
            _ => false,
        }
    }

    pub fn home_path(&self) -> &'static str {
        if self.allows(Action::ViewBlockchains) {
            "/blockchains"
        } else {
            "/blocks"
        }
    }
}

pub const ROLES: [&str; 3] = ["viewer", "operator", "admin"];

pub struct Nav {
    pub active: &'static str,
    pub username: String,
    pub role: String,
    pub show_blockchains: bool,
    pub show_assets: bool,
    pub show_blocks: bool,
    pub show_addresses: bool,
    pub show_transactions: bool,
    pub show_transfers: bool,
    pub show_admin_users: bool,
    pub can_manage_blockchains: bool,
    pub can_manage_assets: bool,
    pub can_manage_addresses: bool,
    pub can_manage_admin_users: bool,
}

impl Nav {
    pub fn new(user: &CurrentUser, active: &'static str) -> Self {
        Self {
            active,
            username: user.username.clone(),
            role: user.role.clone(),
            show_blockchains: user.allows(Action::ViewBlockchains),
            show_assets: user.allows(Action::ViewAssets),
            show_blocks: user.allows(Action::ViewBlocks),
            show_addresses: user.allows(Action::ViewAddresses),
            show_transactions: user.allows(Action::ViewTransactions),
            show_transfers: user.allows(Action::ViewTransfers),
            show_admin_users: user.allows(Action::ManageAdminUsers),
            can_manage_blockchains: user.allows(Action::ManageBlockchains),
            can_manage_assets: user.allows(Action::ManageAssets),
            can_manage_addresses: user.allows(Action::ManageAddresses),
            can_manage_admin_users: user.allows(Action::ManageAdminUsers),
        }
    }
}
