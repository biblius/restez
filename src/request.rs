pub mod ctype;
pub mod url;

use iced::widget::scrollable;

use iced::Length;
use iced::{
    Element,
    Length::{Fill, FillPortion},
    widget::{
        button, column, container, responsive, row, rule, space::horizontal, text, text_input,
    },
};
use reqwest::{
    Body, Method, StatusCode,
    header::{self, HeaderMap, HeaderValue},
};
use std::{collections::HashMap, str::FromStr};

use crate::{
    AppResult, Message,
    db::{RequestHeader, RequestParams, WorkspaceEntry},
    request::ctype::ContentType,
};

pub const DEFAULT_HEADERS: &'static [(&'static str, &'static str)] = &[
    ("user-agent", "RestEZ/0.0.1"),
    ("accept", "*/*"),
    ("accept-encoding", "gzip, defalte, br"),
];

pub async fn send(client: reqwest::Client, req: HttpRequestParameters) -> AppResult<HttpResponse> {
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
            Some(Body::from(body.content))
        }
        None => None,
    };

    let mut req = client.request(method, url).headers(headers);

    if let Some(body) = body {
        req = req.body(body)
    }

    let res = match req.send().await {
        Ok(res) => {
            tracing::debug!(
                "{} {} {:?} {:#?}",
                res.remote_addr()
                    .map(|addr| addr.to_string())
                    .unwrap_or(String::new()),
                res.status(),
                res.content_length(),
                res.headers()
            );
            let status = res.status();
            let headers = res.headers().clone();
            let body = ResponseBody::try_from_response(res).await?;
            HttpResponse::new(status, headers, body)
        }
        Err(e) => return Err(e.into()),
    };

    Ok(res)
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

    pub fn view_req<'a>(&'a self) -> Element<'a, Message> {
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
        ];

        if self.show_params {
            param_section = param_section.push(text("TODO: REQUEST PARAMS"));
        }

        param_section = param_section.push(rule::horizontal(4));

        // Section for custom headers
        let mut header_section = column![
            button(text(if self.show_headers {
                "v Headers"
            } else {
                "> Headers"
            }))
            .on_press(Message::Request(RequestMessage::SectionUpdate(
                RequestSectionUpdate::Headers
            ))),
        ];

        if self.show_headers {
            header_section = header_section.push(text("TODO: REQUEST HEADERS"));
        }

        header_section = header_section.push(rule::horizontal(4));

        let mut body_section = column![
            button(text(if self.show_body { "v Body" } else { "> Body" })).on_press(
                Message::Request(RequestMessage::SectionUpdate(RequestSectionUpdate::Body))
            )
        ];

        if self.show_body {
            body_section = body_section.push(text("TODO: REQUEST BODY"));
        }

        body_section = body_section.push(rule::horizontal(4));

        scrollable(column![
            url_input,
            param_section,
            header_section,
            body_section
        ])
        .width(Fill)
        .height(Fill)
        .into()
    }

    pub fn view_res<'a>(
        &'a self,
        last_response: Option<&'a HttpResponse>,
        running: bool,
    ) -> Element<'a, Message> {
        if running {
            container("Running").width(Fill).center(Fill).into()
        } else if let Some(res) = last_response {
            let icon = if res.status.is_success() { "o" } else { "x" };
            let ctype = if let Some(ct) = res.headers.get(header::CONTENT_TYPE) {
                match ct.to_str() {
                    Ok(ct) => ct,
                    Err(e) => {
                        tracing::warn!("unable to parse content-type header: {e}");
                        "unknown"
                    }
                }
            } else {
                "unknown"
            };

            let header = container(row![
                text(res.status.as_u16()).width(Fill).center(),
                text(res.status.canonical_reason().unwrap_or(""))
                    .width(Fill)
                    .center(),
                text(ctype).width(FillPortion(10)).center(),
                horizontal().width(Fill),
                text(icon).width(Fill).center(),
            ])
            .height(Length::Fixed(40.))
            .padding(5);

            let body = match &res.body {
                Some(b) => match b {
                    ResponseBody::Text(value) | ResponseBody::Json(value) => {
                        container(text(value.trim()).wrapping(text::Wrapping::Word))
                    }
                },
                None => container(""),
            }
            .padding(5);

            let body = scrollable(body)
                .height(FillPortion(15))
                // .direction(Direction::Both {
                //     vertical: Scrollbar::default(),
                //     horizontal: Scrollbar::default(),
                // });
            ;

            column![header, body].width(Fill).height(Fill).into()
        } else {
            container(text("No response").center())
                .width(Fill)
                .height(Fill)
                .center(Fill)
                .style(|_| iced::widget::container::Style {
                    text_color: Some(iced::Color::from_rgba(1., 1., 1., 0.7)),
                    background: None,
                    border: iced::Border {
                        color: iced::Color::WHITE,
                        width: 1.,
                        radius: 0.0.into(),
                    },
                    shadow: iced::Shadow::default(),
                    snap: true,
                })
                .into()
        }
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
pub struct HttpResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Option<ResponseBody>,
}

impl HttpResponse {
    pub fn new(status: StatusCode, headers: HeaderMap, body: Option<ResponseBody>) -> Self {
        Self {
            status,
            headers,
            body,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ResponseBody {
    Text(String),

    /// A pretty printed JSON string
    Json(String),
    // TODO:
    // Xml(String),
    // HTML
    // Binary
}

impl ResponseBody {
    pub fn len(&self) -> usize {
        match self {
            ResponseBody::Text(t) => t.len(),
            ResponseBody::Json(t) => t.len(),
        }
    }
    pub async fn try_from_response(res: reqwest::Response) -> AppResult<Option<Self>> {
        if res.content_length().is_none() {
            tracing::debug!("Response no content");
        }

        let Some(ct) = res.headers().get(header::CONTENT_TYPE) else {
            tracing::warn!(
                "Response does not contain content-type header, attempting to read as text"
            );
            return Ok(Some(Self::Text(res.text().await?)));
        };

        let ct = match ct.to_str() {
            Ok(ct) => ct,
            Err(e) => {
                tracing::warn!("Unable to parse content-type header: {e}");
                return Err(e.into());
            }
        };

        let ct: mime::Mime = ct.parse()?;

        if ct.subtype() == mime::JSON || ct.suffix().is_some_and(|s| s == mime::JSON) {
            tracing::debug!("reading body");
            let json = serde_json::to_string_pretty(&res.json::<serde_json::Value>().await?)?;
            tracing::debug!("body read");
            return Ok(Some(Self::Json(json)));
        }

        if ct.type_() == mime::TEXT {
            tracing::debug!("reading body");
            let text = res.text().await?;
            tracing::debug!("body read");
            return Ok(Some(Self::Text(text)));
        }

        tracing::warn!("Body did not match anything!");

        Ok(None)
    }
}

#[derive(Debug, Clone)]
pub struct RequestBody {
    pub content: String,
    pub ty: ContentType,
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

#[derive(Debug, Clone)]
pub enum ResponseMessage {
    Success(i64, HttpResponse),
    Error(i64, String),
}
