use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    ShowWindow,
    ToggleAutostart,
    SyncAutostart(bool),
    SyncLang(Lang),
    RefreshTrayTooltip,
    Quit,
}
