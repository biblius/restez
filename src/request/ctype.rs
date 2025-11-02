use sqlx::error::BoxDynError;

#[derive(Debug, Clone)]
pub enum ContentType {
    Text,
    Json,
    Xml,
    FormData,
    FormUrlEncoded,
    // TODO: files
    // Binary(reqwest::Body::)
}

impl ContentType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContentType::Text => "text",
            ContentType::Json => "json",
            ContentType::Xml => "xml",
            ContentType::FormData => "form_data",
            ContentType::FormUrlEncoded => "form_urlencoded",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "text" => Some(ContentType::Text),
            "json" => Some(ContentType::Json),
            "xml" => Some(ContentType::Xml),
            "form_data" => Some(ContentType::FormData),
            "form_urlencoded" => Some(ContentType::FormUrlEncoded),
            _ => None,
        }
    }
}

// SQLx

impl sqlx::Type<sqlx::Sqlite> for ContentType {
    fn type_info() -> sqlx::sqlite::SqliteTypeInfo {
        <&str as sqlx::Type<sqlx::Sqlite>>::type_info()
    }
}

impl<'q> sqlx::Encode<'q, sqlx::Sqlite> for ContentType {
    fn encode_by_ref(
        &self,
        buf: &mut Vec<sqlx::sqlite::SqliteArgumentValue<'q>>,
    ) -> Result<sqlx::encode::IsNull, BoxDynError> {
        <&str as sqlx::Encode<sqlx::Sqlite>>::encode(self.as_str(), buf)
    }
}

impl<'r> sqlx::Decode<'r, sqlx::Sqlite> for ContentType {
    fn decode(value: sqlx::sqlite::SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        let s = <&str as sqlx::Decode<sqlx::Sqlite>>::decode(value)?;
        ContentType::from_str(s).ok_or_else(|| format!("invalid content type: {}", s).into())
    }
}
