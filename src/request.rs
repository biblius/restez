use std::{collections::HashMap, str::FromStr};

use iced::{
    Element,
    Length::FillPortion,
    widget::{button, column, container, row, rule, text, text_input},
};
use nom::{
    Parser,
    bytes::complete::{tag, take_until, take_until1, take_while, take_while1},
    character::complete::char,
    multi::many0,
    sequence::{preceded, separated_pair},
};
use reqwest::{
    Body, Method,
    header::{self, HeaderMap, HeaderValue},
};
use sqlx::error::BoxDynError;

use crate::{
    Message,
    db::{RequestHeader, RequestParams, WorkspaceEntry},
};

pub const DEFAULT_HEADERS: &'static [(&'static str, &'static str)] = &[
    ("user-agent", "RestEZ/0.0.1"),
    ("accept", "*/*"),
    ("accept-encoding", "gzip, defalte, br"),
];

pub async fn send(
    client: reqwest::Client,
    req: HttpRequestParameters,
) -> Result<Option<String>, String> {
    let HttpRequestParameters {
        url,
        method,
        mut headers,
        body,
    } = req;

    fn insert_ct_if_missing(headers: &mut HeaderMap, value: &'static str) {
        if !headers.contains_key(header::CONTENT_TYPE) {
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(value));
        }
    }

    let body = match body {
        Some(body) => {
            match body.ty {
                ContentType::Text => insert_ct_if_missing(&mut headers, "text/plain"),
                ContentType::Json => insert_ct_if_missing(&mut headers, "application/json"),
                ContentType::Xml => insert_ct_if_missing(&mut headers, "application/xml"),
                // Handled by reqwest
                ContentType::FormData | ContentType::FormUrlEncoded => {}
            };
            let body = match Body::try_from(body.content) {
                Ok(b) => b,
                Err(e) => return Err(e.to_string()),
            };
            Some(body)
        }
        None => None,
    };

    let mut req = client.request(method, url).headers(headers);

    if let Some(body) = body {
        req = req.body(body)
    }

    let res = req.send().await;

    let content = res.unwrap().text().await.unwrap();

    tracing::debug!("content: {content}");

    Ok(None)
}

#[derive(Debug, Clone)]
pub struct WorkspaceRequest {
    /// Workspace entry representing this request.
    pub entry: WorkspaceEntry,

    /// Request method.
    pub method: String,

    /// The request URL
    pub url: String,

    /// Request HTTP body.
    pub body: Option<RequestBody>,

    /// HTTP header names => values.
    pub headers: HashMap<String, String>,

    // View options
    pub show_params: bool,
    pub show_headers: bool,
    pub show_body: bool,
}

impl WorkspaceRequest {
    pub fn new(entry: WorkspaceEntry, method: String, url: String) -> Self {
        Self {
            entry,
            method,
            url,
            body: None,
            headers: HashMap::new(),
            show_body: false,
            show_params: false,
            show_headers: false,
        }
    }

    pub fn view<'a>(&'a self) -> Element<'a, Message> {
        let url_input = row![
            button(text(&self.method)).width(FillPortion(1)),
            text_input("", &self.url)
                .width(FillPortion(11))
                .on_input(|content| Message::Request(RequestMessage::UrlUpdated(content))),
            button("Send")
                .width(FillPortion(1))
                .on_press(Message::Request(RequestMessage::Run(self.entry.id)))
        ];

        // Section for path and query parameters
        let mut param_section = column![
            button(text(if self.show_params {
                "v Parameters"
            } else {
                "> Parameters"
            }))
            .on_press(Message::Request(RequestMessage::SectionUpdate(
                RequestSectionUpdate::Params
            ))),
            rule::horizontal(4)
        ];

        if self.show_params {
            param_section = param_section.push(text("TODO: REQUEST PARAMS"));
        }

        // Section for custom headers
        let mut header_section = column![
            button(text(if self.show_params {
                "v Headers"
            } else {
                "> Headers"
            }))
            .on_press(Message::Request(RequestMessage::SectionUpdate(
                RequestSectionUpdate::Headers
            ))),
            rule::horizontal(4),
        ];

        if self.show_headers {
            header_section = header_section.push(text("TODO: REQUEST HEADERS"));
        }

        let mut body_section = column![
            button(text(if self.show_params { "v Body" } else { "> Body" })).on_press(
                Message::Request(RequestMessage::SectionUpdate(RequestSectionUpdate::Body))
            ),
            rule::horizontal(4)
        ];

        if self.show_body {
            body_section = body_section.push(text("TODO: REQUEST BODY"));
        }

        let content = column![url_input, param_section, header_section, body_section];

        container(content).into()
    }

    pub fn from_params_and_headers(
        entry: WorkspaceEntry,
        params: RequestParams,
        headers: Vec<RequestHeader>,
    ) -> Self {
        let body = match (params.body, params.content_type) {
            (Some(content), Some(ty)) => Some(RequestBody { content, ty }),
            (None, None) => None,
            _ => panic!("body and content_type must both be present"),
        };
        WorkspaceRequest {
            entry,
            method: params.method,
            url: params.url,
            body,
            headers: headers.into_iter().map(|h| (h.name, h.value)).collect(),
            show_params: false,
            show_headers: false,
            show_body: false,
        }
    }
}

/// Finalized request parameters obtained from a [WorkspaceRequest].
#[derive(Debug)]
pub struct HttpRequestParameters {
    pub url: String,
    pub method: reqwest::Method,
    pub headers: HeaderMap,
    pub body: Option<RequestBody>,
}

#[derive(Debug, Clone)]
pub struct RequestBody {
    pub content: String,
    pub ty: ContentType,
}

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

// ---- SQLx integration ----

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

impl TryFrom<WorkspaceRequest> for HttpRequestParameters {
    type Error = String;

    fn try_from(value: WorkspaceRequest) -> Result<Self, String> {
        let method = match Method::from_str(&value.method) {
            Ok(m) => m,
            Err(e) => return Err(e.to_string()),
        };

        let headers = match HeaderMap::try_from(&value.headers) {
            Ok(h) => h,
            Err(e) => return Err(e.to_string()),
        };

        Ok(Self {
            url: value.url,
            method,
            headers,
            body: value.body,
        })
    }
}

#[derive(Debug, Clone)]
pub enum RequestMessage {
    UrlUpdated(String),
    Run(i64),
    SectionUpdate(RequestSectionUpdate),
}

#[derive(Debug, Clone, Copy)]
pub enum RequestSectionUpdate {
    Params,
    Headers,
    Body,
}

/// A fully deconstructed URL from a workspace request.
/// Used as an intermediate step for populating the final URL with variables.
#[derive(Debug)]
pub struct RequestUrl<'a> {
    /// The URL scheme, e.g. `http`.
    pub scheme: &'a str,

    /// The URL host, includes the port if specified.
    pub host: &'a str,

    /// The URL path segments.
    ///
    /// All segments will be formatted as `/segment`, meaning empty Static
    /// fields represent a `/`, which is usually trailing.
    pub path: Vec<Segment<'a>>,

    /// Query parameters.
    pub query_params: Vec<(&'a str, &'a str)>,
}

impl<'a> RequestUrl<'a> {
    pub fn parse(input: &'a str) -> Result<Self, nom::Err<nom::error::Error<&'a str>>> {
        let (input, scheme) = take_while1(char::is_alphabetic)(input)?;

        let (input, _) = tag("://")(input)?;

        let mut path_parser = many0(preceded(
            char('/'),
            take_while(|c: char| c.is_ascii_alphanumeric() || c == ':'),
        ));

        let result = take_until1::<_, _, nom::error::Error<_>>("?")(input);
        match result {
            // URL has query parameters
            Ok((query, path)) => {
                // Parse query
                // First char will always be a '?' since we parsed succesfully
                let mut query = &query[1..];
                let mut query_params = vec![];

                loop {
                    if query.is_empty() {
                        break;
                    }

                    let (i, params) = separated_pair(
                        take_while(|c: char| c != '='),
                        char('='),
                        take_while(|c: char| c != '&'),
                    )
                    .parse(query)?;

                    query = i;
                    query_params.push((params.0, params.1));

                    if let Ok((i, _)) = char::<_, nom::error::Error<_>>('&').parse(query) {
                        query = i;
                    }
                }

                debug_assert!(query.is_empty());

                // Check path segments

                match take_until::<_, _, nom::error::Error<_>>("/")(path) {
                    // Path exists
                    Ok((path, host)) => {
                        let (input, segments) = path_parser.parse(path)?;
                        debug_assert!(input.is_empty());
                        Ok(RequestUrl {
                            scheme,
                            host,
                            path: segments
                                .into_iter()
                                .map(|segment| {
                                    segment
                                        .strip_prefix(':')
                                        .map_or(Segment::Static(segment), Segment::Dynamic)
                                })
                                .collect(),
                            query_params,
                        })
                    }

                    // No path segments
                    Err(_) => Ok(RequestUrl {
                        scheme,
                        host: path,
                        path: vec![],
                        query_params,
                    }),
                }
            }
            // No query params
            Err(_) => {
                match take_until::<_, _, nom::error::Error<_>>("/")(input) {
                    // Path exists
                    Ok((path, host)) => {
                        let (input, segments) = path_parser.parse(path)?;
                        debug_assert!(input.is_empty());
                        Ok(RequestUrl {
                            scheme,
                            host,
                            path: segments
                                .into_iter()
                                .map(|segment| {
                                    segment
                                        .strip_prefix(':')
                                        .map_or(Segment::Static(segment), Segment::Dynamic)
                                })
                                .collect(),
                            query_params: vec![],
                        })
                    }
                    // No path segments
                    Err(_) => Ok(RequestUrl {
                        scheme,
                        host: input,
                        path: vec![],
                        query_params: vec![],
                    }),
                }
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Segment<'a> {
    /// Path segments that do not change.
    /// The value is the final path value.
    Static(&'a str),

    /// Path segments that depend on request configuration.
    /// The value is the name of the variable in the request configuration
    /// that contains the final path value.
    Dynamic(&'a str),
}

#[cfg(test)]
mod tests {
    use super::{RequestUrl, Segment};

    #[test]
    fn parses_path_placeholders() {
        let input = "http://localhost:4000/foo/:bar/bax";

        let expected_path = vec![
            Segment::Static("foo"),
            Segment::Dynamic("bar"),
            Segment::Static("bax"),
        ];

        let url = RequestUrl::parse(input).unwrap();

        assert_eq!("http", url.scheme);
        assert_eq!("localhost:4000", url.host);
        assert_eq!(expected_path, url.path);
        assert!(url.query_params.is_empty());
    }

    #[test]
    fn parses_path_placeholders_trailing_slash() {
        let input = "http://localhost:4000/foo/:bar/bax/";

        let expected_path = vec![
            Segment::Static("foo"),
            Segment::Dynamic("bar"),
            Segment::Static("bax"),
            Segment::Static(""),
        ];

        let url = RequestUrl::parse(input).unwrap();

        assert_eq!("http", url.scheme);
        assert_eq!("localhost:4000", url.host);
        assert_eq!(expected_path, url.path);
        assert!(url.query_params.is_empty());
    }

    #[test]
    fn parses_no_path_segments() {
        let input = "http://localhost:4000";

        let url = RequestUrl::parse(input).unwrap();

        assert_eq!("http", url.scheme);
        assert_eq!("localhost:4000", url.host);
        assert!(url.path.is_empty());
        assert!(url.query_params.is_empty());
    }

    #[test]
    fn parse_no_path_segments_trailing_slash() {
        let input = "http://localhost:4000/";

        let url = RequestUrl::parse(input).unwrap();

        assert_eq!("http", url.scheme);
        assert_eq!("localhost:4000", url.host);
        assert_eq!(vec![Segment::Static("")], url.path);
        assert!(url.query_params.is_empty());
    }

    #[test]
    fn parse_query_params_no_path() {
        let input = "http://localhost:4000?foo=bar&baz=bax";

        let url = RequestUrl::parse(input).unwrap();

        assert_eq!("http", url.scheme);
        assert_eq!("localhost:4000", url.host);
        assert!(url.path.is_empty());
        assert_eq!(vec![("foo", "bar"), ("baz", "bax")], url.query_params);
    }

    #[test]
    fn parse_query_params_with_path() {
        let input = "http://localhost:4000/foo/:bar?foo=bar&baz=bax";

        let url = RequestUrl::parse(input).unwrap();

        assert_eq!("http", url.scheme);
        assert_eq!("localhost:4000", url.host);
        assert_eq!(
            vec![Segment::Static("foo"), Segment::Dynamic("bar")],
            url.path
        );
        assert_eq!(vec![("foo", "bar"), ("baz", "bax")], url.query_params);
    }
}
