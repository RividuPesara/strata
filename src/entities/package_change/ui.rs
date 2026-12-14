use super::model::ChangeKind;
use crate::shared::ui::Tone;

pub struct KindInfo {
    pub label: &'static str,
    pub tone: Tone,
    pub icon: &'static str,
}

pub const KINDS: [ChangeKind; 4] = [
    ChangeKind::Upgraded,
    ChangeKind::Downgraded,
    ChangeKind::Added,
    ChangeKind::Removed,
];

pub fn kind_info(kind: ChangeKind) -> KindInfo {
    match kind {
        ChangeKind::Upgraded => KindInfo {
            label: "Upgraded",
            tone: Tone::Info,
            icon: "go-up-symbolic",
        },
        ChangeKind::Downgraded => KindInfo {
            label: "Downgraded",
            tone: Tone::Warning,
            icon: "go-down-symbolic",
        },
        ChangeKind::Added => KindInfo {
            label: "Added",
            tone: Tone::Positive,
            icon: "list-add-symbolic",
        },
        ChangeKind::Removed => KindInfo {
            label: "Removed",
            tone: Tone::Danger,
            icon: "list-remove-symbolic",
        },
    }
}
