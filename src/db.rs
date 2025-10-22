use crate::{
    data::{TemplateEnvironmentVariable, WorkspaceEnvironment},
    model::{WorkspaceCollection, WorkspaceEntryItem, WorkspaceRequest},
};
use sqlx::Type;
use sqlx::sqlite::SqlitePool;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct WorkspaceEnv {
    pub id: i64,
    pub workspace_id: i64,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct WorkspaceEnvVariable {
    pub id: i64,
    pub env_id: i64,
    pub name: String,
    pub value: Option<String>,
    pub secret: bool,
}

#[derive(Debug, Clone)]
pub struct WorkspaceEntry {
    pub id: i64,
    pub workspace_id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub r#type: WorkspaceEntryType,
}

#[derive(Debug, Clone)]
pub struct RequestParams {
    /// ID of the workspace entry representing this request.
    pub id: i64,
    pub method: String,
    pub url: String,
    pub content_type: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RequestHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub enum WorkspaceEntryCreate {
    Collection {
        name: String,
        workspace_id: i64,
        parent_id: Option<i64>,
    },
    Request {
        name: String,
        workspace_id: i64,
        parent_id: Option<i64>,
        method: String,
        url: String,
    },
}

#[derive(Debug, Clone, Copy, Type)]
#[sqlx(type_name = "INTEGER")]
pub enum WorkspaceEntryType {
    Request,
    Collection,
}

impl From<i64> for WorkspaceEntryType {
    fn from(value: i64) -> Self {
        match value {
            0 => Self::Request,
            1 => Self::Collection,
            _ => panic!("unrecognized entry type: {value}"),
        }
    }
}

pub async fn init(url: &str) -> SqlitePool {
    let pool = SqlitePool::connect(url)
        .await
        .expect("error while connecting to db");

    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("error in migrations");

    pool
}

pub async fn create_workspace(db: SqlitePool, name: String) -> Result<Workspace, String> {
    match sqlx::query_as!(
        Workspace,
        "INSERT INTO workspaces (name) VALUES (?) RETURNING id, name",
        name
    )
    .fetch_one(&db)
    .await
    {
        Ok(workspace) => Ok(workspace),
        Err(e) => Err(e.to_string()),
    }
}

pub async fn list_workspaces(db: SqlitePool) -> Result<Vec<Workspace>, String> {
    match sqlx::query_as!(Workspace, "SELECT id, name FROM workspaces")
        .fetch_all(&db)
        .await
    {
        Ok(workspaces) => Ok(workspaces),
        Err(e) => Err(e.to_string()),
    }
}

pub async fn create_workspace_entry(
    db: SqlitePool,
    entry: WorkspaceEntryCreate,
) -> Result<WorkspaceEntryItem, String> {
    match entry {
        WorkspaceEntryCreate::Collection {
            name,
            workspace_id,
            parent_id,
        } => {
            let entry = sqlx::query_as!(
                WorkspaceEntry,
                r#"INSERT INTO workspace_entries(name, workspace_id, parent_id, type) VALUES (?, ?, ?, ?) 
                   RETURNING id, workspace_id, parent_id, name, type"#,
                name,
                workspace_id,
                parent_id,
                1)
            .fetch_one(&db).await.unwrap();

            let collection = WorkspaceCollection { entry };

            Ok(WorkspaceEntryItem::Collection(collection))
        }
        WorkspaceEntryCreate::Request {
            name,
            workspace_id,
            parent_id,
            method,
            url,
        } => {
            let mut tx = db
                .begin()
                .await
                .map_err(|e| format!("Failed to start transaction: {}", e))?;

            let request = sqlx::query_as!(
                WorkspaceEntry,
                r#"INSERT INTO workspace_entries(name, workspace_id, parent_id, type) VALUES (?, ?, ?, ?) 
                   RETURNING id, workspace_id, name, parent_id, type"#,
                name,
                workspace_id,
                parent_id,
                0)
            .fetch_one(&mut *tx).await.unwrap();

            sqlx::query!(
                "INSERT INTO request_params(workspace_id, request_id, method, url) VALUES (?, ?, ?, ?)",
                workspace_id,
                request.id,
                method,
                url
            )
            .execute(&mut *tx)
            .await
            .unwrap();

            tx.commit()
                .await
                .map_err(|e| format!("Failed to commit transaction: {}", e))?;

            let request = WorkspaceRequest {
                entry: request,
                method,
                url,
                body: None,
                content_type: None,
                headers: vec![],
            };

            Ok(WorkspaceEntryItem::Request(request))
        }
    }
}

pub async fn get_workspace_entries(
    db: SqlitePool,
    workspace_id: i64,
) -> Result<Vec<WorkspaceEntryItem>, String> {
    let entries = sqlx::query_as!(
        WorkspaceEntry,
        "SELECT id, workspace_id, parent_id, name, type FROM workspace_entries WHERE workspace_id = ?",
        workspace_id,
    )
    .fetch_all(&db)
    .await
    .map_err(|e| e.to_string())?;

    let mut request_params: HashMap<i64, RequestParams> = sqlx::query_as!(
        RequestParams,
        r#"
           SELECT rp.request_id as id, method as 'method!', url as 'url!', content_type, body
           FROM request_params rp
           LEFT JOIN request_bodies rb ON rp.request_id = rb.request_id
           WHERE workspace_id = ? 
        "#,
        workspace_id
    )
    .fetch_all(&db)
    .await
    .map_err(|e| e.to_string())?
    .into_iter()
    .map(|req| (req.id, req))
    .collect();

    let mut out: Vec<WorkspaceEntryItem> = vec![];

    for entry in entries {
        match entry.r#type {
            WorkspaceEntryType::Request => {
                let headers = sqlx::query_as!(
                    RequestHeader,
                    "SELECT name, value FROM request_headers WHERE request_id = ?",
                    entry.id
                )
                .fetch_all(&db)
                .await
                .map_err(|e| e.to_string())?;

                let Some(params) = request_params.remove(&entry.id) else {
                    tracing::warn!("request {} has no params!", entry.id);
                    continue;
                };

                let req = WorkspaceRequest::from_params_and_headers(entry, params, headers);
                out.push(WorkspaceEntryItem::new_req(req));
            }
            WorkspaceEntryType::Collection => {
                let col = WorkspaceCollection {
                    entry: entry.clone(),
                };
                out.push(WorkspaceEntryItem::new_col(col));
            }
        }
    }

    Ok(out)
}

pub async fn get_environments(
    db: SqlitePool,
    workspace_id: i64,
) -> Result<HashMap<i64, WorkspaceEnvironment>, String> {
    let envs = get_workspace_envs(db.clone(), workspace_id).await?;

    let mut out = HashMap::with_capacity(envs.len());

    for env in envs {
        let variables = get_workspace_env_variables(db.clone(), env.id).await?;

        out.insert(
            env.id,
            WorkspaceEnvironment {
                id: env.id,
                name: env.name,
                variables: variables
                    .into_iter()
                    .map(|v| {
                        (
                            v.name.clone(),
                            TemplateEnvironmentVariable {
                                id: v.id,
                                name: v.name,
                                value: v.value,
                                secret: v.secret,
                            },
                        )
                    })
                    .collect(),
            },
        );
    }

    Ok(out)
}

pub async fn get_workspace_envs(
    db: SqlitePool,
    workspace_id: i64,
) -> Result<Vec<WorkspaceEnv>, String> {
    match sqlx::query_as!(
        WorkspaceEnv,
        "SELECT id, workspace_id, name FROM workspace_envs WHERE workspace_id = $1",
        workspace_id
    )
    .fetch_all(&db)
    .await
    {
        Ok(envs) => Ok(envs),
        Err(e) => Err(e.to_string()),
    }
}

pub async fn get_workspace_env_variables(
    db: SqlitePool,
    env_id: i64,
) -> Result<Vec<WorkspaceEnvVariable>, String> {
    match sqlx::query_as!(
        WorkspaceEnvVariable,
        "SELECT id, env_id, name, value, secret FROM workspace_env_variables WHERE env_id = $1",
        env_id
    )
    .fetch_all(&db)
    .await
    {
        Ok(envs) => Ok(envs),
        Err(e) => Err(e.to_string()),
    }
}
