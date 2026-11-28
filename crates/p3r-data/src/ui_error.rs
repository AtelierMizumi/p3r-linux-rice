//! Error type shared by the Camp UI data readers (`plg`, `uim`, `spr`, `ui_tables`).

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum UiDataError {
    #[error("json: {0}")]
    Json(String),
    #[error("missing {0}")]
    Missing(String),
    #[error("inconsistent data: {0}")]
    Inconsistent(String),
}
