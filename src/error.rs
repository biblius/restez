#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("{0}")]
    Reqwest(#[from] reqwest::Error),
    #[error("{0}")]
    HeaderToStr(#[from] reqwest::header::ToStrError),
    #[error("{0}")]
    MimeFromStr(#[from] mime::FromStrError),
    #[error("{0}")]
    SerdeJson(#[from] serde_json::Error),
}
