//! GitHub GraphQL API client.
//!
//! Fetches user stats (repos, stars, followers, commits, line changes) with
//! retry/backoff handling. All queries use GraphQL variables rather than
//! interpolating values into query text.

use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use reqwest::header::RETRY_AFTER;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::sleep;

const MAX_RETRIES: usize = 4;
const INITIAL_BACKOFF_MS: u64 = 250;
const DEFAULT_RETRY_AFTER_SECS: u64 = 2;
const REQUEST_TIMEOUT_SECS: u64 = 30;
const MAX_CONCURRENT_REPOS: usize = 8;

/// Exponential backoff with a small amount of jitter so retries from parallel
/// requests do not line up.
fn retry_backoff_ms(base_ms: u64) -> u64 {
    let jitter_bound = (base_ms / 4).max(1);
    let jitter = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::from(d.subsec_nanos()) % jitter_bound)
        .unwrap_or(0);
    base_ms.saturating_add(jitter)
}

#[derive(Deserialize)]
struct CountObj {
    #[serde(rename = "totalCount")]
    total_count: u64,
}

#[derive(Deserialize)]
struct GraphQLResponse<T> {
    data: Option<T>,
}

#[derive(Deserialize)]
struct UserData<T> {
    user: Option<T>,
}

#[derive(Deserialize)]
struct RepositoryData<T> {
    repository: Option<T>,
}

#[derive(Deserialize)]
struct PageInfo {
    #[serde(rename = "hasNextPage")]
    has_next_page: bool,
    #[serde(rename = "endCursor")]
    end_cursor: Option<String>,
}

#[derive(Clone)]
pub struct GithubClient {
    token: Arc<String>,
    user_agent: Arc<String>,
    http: Arc<Client>,
}

#[derive(Clone, Debug, Default)]
pub struct LocStats {
    pub additions: u64,
    pub deletions: u64,
    pub commits: u64,
}

/// A repository owned by the configured user, with the fields needed for the
/// GitHub stats cards.
#[derive(Clone, Debug)]
pub struct OwnedRepo {
    pub name: String,
    pub stars: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Stats {
    pub repos: u32,
    pub stars: u32,
    pub followers: u32,
    /// All-time commits by the user on default branches of owned repos.
    pub commits_total: u32,
    pub contributed_repos: u32,
    pub loc_add: u64,
    pub loc_del: u64,
}

impl Stats {
    pub async fn fetch(client: &GithubClient, username: &str) -> Result<Self> {
        let (repos, followers, contributed_repos) = tokio::try_join!(
            client.list_owned_repos(username),
            client.follower_count(username),
            client.contributed_repos(username),
        )?;

        let stars = repos
            .iter()
            .fold(0u64, |acc, r| acc.saturating_add(r.stars));
        let loc = client.total_loc(username, &repos).await?;

        Ok(Self {
            repos: u32::try_from(repos.len()).unwrap_or(u32::MAX),
            stars: u32::try_from(stars).unwrap_or(u32::MAX),
            followers,
            commits_total: u32::try_from(loc.commits).unwrap_or(u32::MAX),
            contributed_repos,
            loc_add: loc.additions,
            loc_del: loc.deletions,
        })
    }
}

impl GithubClient {
    pub fn new(user_agent: &str) -> Result<Self> {
        let token =
            std::env::var("ACCESS_TOKEN").context("ACCESS_TOKEN environment variable not set")?;
        let http = Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .build()
            .context("Failed to create HTTP client")?;
        Ok(Self {
            token: Arc::new(token),
            user_agent: Arc::new(user_agent.to_string()),
            http: Arc::new(http),
        })
    }

    async fn graphql(&self, query: &str, variables: Value) -> Result<Value> {
        let body = json!({ "query": query, "variables": variables });
        let mut attempt = 0usize;

        loop {
            attempt += 1;

            let resp = self
                .http
                .post("https://api.github.com/graphql")
                .bearer_auth(&*self.token)
                .header("User-Agent", &*self.user_agent)
                .json(&body)
                .send()
                .await
                .map_err(|e| anyhow!("Network error sending GraphQL request: {e}"))?;

            let status = resp.status();
            let headers = resp.headers().clone();
            let text = resp
                .text()
                .await
                .map_err(|e| anyhow!("Failed to read GraphQL response body: {e}"))?;

            let retry_after = headers
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());

            // GitHub reports secondary rate limits as 403 with Retry-After, and
            // primary limits as 429.
            let rate_limited =
                status.as_u16() == 429 || (status.as_u16() == 403 && retry_after.is_some());

            if rate_limited {
                if attempt >= MAX_RETRIES {
                    return Err(anyhow!(
                        "GitHub API rate-limited (HTTP {}) and retries exhausted: {text}",
                        status.as_u16()
                    ));
                }
                let wait_secs = retry_after.unwrap_or(DEFAULT_RETRY_AFTER_SECS);
                sleep(Duration::from_secs(wait_secs)).await;
                continue;
            }

            if status.is_server_error() {
                if attempt >= MAX_RETRIES {
                    return Err(anyhow!(
                        "GitHub API returned HTTP {} after {} attempts: {text}",
                        status.as_u16(),
                        attempt
                    ));
                }
                let base = INITIAL_BACKOFF_MS.saturating_mul(1 << (attempt - 1));
                sleep(Duration::from_millis(retry_backoff_ms(base))).await;
                continue;
            }

            let json: Value = serde_json::from_str(&text).with_context(|| {
                format!(
                    "Failed to parse JSON from GitHub (HTTP {})",
                    status.as_u16()
                )
            })?;

            if let Some(errors) = json.get("errors") {
                return Err(anyhow!("GraphQL reported errors: {errors:#}"));
            }

            if status.is_success() {
                return Ok(json);
            }

            return Err(anyhow!(
                "GitHub API returned HTTP {}: {json:#}",
                status.as_u16()
            ));
        }
    }

    /// Paginates through every repository owned by the user.
    pub async fn list_owned_repos(&self, username: &str) -> Result<Vec<OwnedRepo>> {
        #[derive(Deserialize)]
        struct Repositories {
            repositories: RepoPage,
        }

        #[derive(Deserialize)]
        struct RepoPage {
            #[serde(rename = "pageInfo")]
            page_info: PageInfo,
            nodes: Option<Vec<RepoNode>>,
        }

        #[derive(Deserialize)]
        struct RepoNode {
            name: String,
            #[serde(rename = "stargazerCount")]
            stargazer_count: u64,
        }

        let query = r#"
            query($login: String!, $after: String) {
                user(login: $login) {
                    repositories(
                        ownerAffiliations: OWNER,
                        first: 100,
                        after: $after
                    ) {
                        pageInfo { hasNextPage endCursor }
                        nodes { name stargazerCount }
                    }
                }
            }
        "#;

        let mut repos = Vec::new();
        let mut cursor: Option<String> = None;

        loop {
            let json = self
                .graphql(query, json!({ "login": username, "after": cursor }))
                .await?;
            let parsed: GraphQLResponse<UserData<Repositories>> = serde_json::from_value(json)
                .context("Failed to deserialize list_owned_repos response")?;

            let Some(page) = parsed.data.and_then(|d| d.user).map(|u| u.repositories) else {
                break;
            };

            if let Some(nodes) = page.nodes {
                repos.extend(nodes.into_iter().map(|n| OwnedRepo {
                    name: n.name,
                    stars: n.stargazer_count,
                }));
            }

            if !page.page_info.has_next_page {
                break;
            }
            cursor = page.page_info.end_cursor;
            if cursor.is_none() {
                break;
            }
        }

        Ok(repos)
    }

    pub async fn follower_count(&self, username: &str) -> Result<u32> {
        #[derive(Deserialize)]
        struct Followers {
            followers: CountObj,
        }

        let query = r#"
            query($login: String!) {
                user(login: $login) {
                    followers { totalCount }
                }
            }
        "#;

        let json = self.graphql(query, json!({ "login": username })).await?;
        let parsed: GraphQLResponse<UserData<Followers>> = serde_json::from_value(json)
            .context("Failed to deserialize follower_count response")?;

        let count = parsed
            .data
            .and_then(|d| d.user)
            .map(|u| u.followers.total_count)
            .unwrap_or(0);

        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    pub async fn contributed_repos(&self, username: &str) -> Result<u32> {
        #[derive(Deserialize)]
        struct ContribRepos {
            repositories: CountObj,
        }

        let query = r#"
            query($login: String!) {
                user(login: $login) {
                    repositories(
                        first: 1,
                        ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER]
                    ) { totalCount }
                }
            }
        "#;

        let json = self.graphql(query, json!({ "login": username })).await?;
        let parsed: GraphQLResponse<UserData<ContribRepos>> = serde_json::from_value(json)
            .context("Failed to deserialize contributed_repos response")?;

        let total = parsed
            .data
            .and_then(|d| d.user)
            .map(|u| u.repositories.total_count)
            .unwrap_or(0);

        Ok(u32::try_from(total).unwrap_or(u32::MAX))
    }

    /// Sums commit additions/deletions/commits by `username` on the default
    /// branch of one repository, following every history page.
    pub async fn repo_loc(&self, username: &str, repo: &str) -> Result<LocStats> {
        #[derive(Deserialize)]
        struct RepoWrapper {
            #[serde(rename = "defaultBranchRef")]
            default_branch_ref: Option<DefaultBranchRef>,
        }

        #[derive(Deserialize)]
        struct DefaultBranchRef {
            target: Option<TargetCommit>,
        }

        #[derive(Deserialize)]
        struct TargetCommit {
            history: Option<CommitHistoryPage>,
        }

        #[derive(Deserialize)]
        struct CommitHistoryPage {
            #[serde(rename = "pageInfo")]
            page_info: PageInfo,
            nodes: Option<Vec<HistoryNode>>,
        }

        #[derive(Deserialize)]
        struct HistoryNode {
            additions: Option<u64>,
            deletions: Option<u64>,
            author: Option<CommitAuthor>,
        }

        #[derive(Deserialize)]
        struct CommitAuthor {
            user: Option<UserLogin>,
        }

        #[derive(Deserialize)]
        struct UserLogin {
            login: Option<String>,
        }

        const QUERY: &str = r#"
            query($owner: String!, $name: String!, $after: String) {
                repository(owner: $owner, name: $name) {
                    defaultBranchRef {
                        target {
                            ... on Commit {
                                history(first: 100, after: $after) {
                                    pageInfo { hasNextPage endCursor }
                                    nodes {
                                        additions
                                        deletions
                                        author { user { login } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        "#;

        let mut stats = LocStats::default();
        let mut cursor: Option<String> = None;

        loop {
            let variables = json!({
                "owner": username,
                "name": repo,
                "after": cursor,
            });
            let json = self.graphql(QUERY, variables).await?;
            let parsed: GraphQLResponse<RepositoryData<RepoWrapper>> = serde_json::from_value(json)
                .context("Failed to deserialize repo_loc (history) response")?;

            let history = parsed
                .data
                .and_then(|d| d.repository)
                .and_then(|r| r.default_branch_ref)
                .and_then(|d| d.target)
                .and_then(|t| t.history);

            let Some(history) = history else {
                return Ok(stats);
            };

            if let Some(nodes) = history.nodes {
                for node in nodes {
                    let author_login = node
                        .author
                        .and_then(|a| a.user)
                        .and_then(|u| u.login)
                        .unwrap_or_default();

                    if author_login == username {
                        stats.commits = stats.commits.saturating_add(1);
                        stats.additions =
                            stats.additions.saturating_add(node.additions.unwrap_or(0));
                        stats.deletions =
                            stats.deletions.saturating_add(node.deletions.unwrap_or(0));
                    }
                }
            }

            if !history.page_info.has_next_page {
                break;
            }
            cursor = history.page_info.end_cursor;
            if cursor.is_none() {
                break;
            }
        }

        Ok(stats)
    }

    /// Fetches line-change stats for every repo with bounded concurrency.
    /// A failed repo is reported on stderr and does not abort the whole run.
    pub async fn total_loc(&self, username: &str, repos: &[OwnedRepo]) -> Result<LocStats> {
        let mut total = LocStats::default();
        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_REPOS));
        let mut tasks = JoinSet::new();

        for repo in repos {
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .context("LOC concurrency semaphore closed")?;
            let client = self.clone();
            let username = username.to_string();
            let repo_name = repo.name.clone();
            tasks.spawn(async move {
                let _permit = permit;
                let result = client.repo_loc(&username, &repo_name).await;
                (repo_name, result)
            });
        }

        let mut failed = 0usize;
        while let Some(joined) = tasks.join_next().await {
            match joined {
                Ok((_repo, Ok(loc))) => {
                    total.additions = total.additions.saturating_add(loc.additions);
                    total.deletions = total.deletions.saturating_add(loc.deletions);
                    total.commits = total.commits.saturating_add(loc.commits);
                }
                Ok((repo, Err(e))) => {
                    failed += 1;
                    eprintln!("Warning: failed to get LOC for repo {repo}: {e:#}");
                }
                Err(join_error) => {
                    failed += 1;
                    eprintln!("Warning: LOC task failed: {join_error}");
                }
            }
        }

        if failed > 0 {
            eprintln!(
                "Warning: failed to get LOC for {failed} of {} repos; totals are partial",
                repos.len()
            );
        }

        Ok(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_backoff_stays_within_jitter_bounds() {
        for base in [0, 1, 4, 250, 2000] {
            let delay = retry_backoff_ms(base);
            let jitter_bound = (base / 4).max(1);
            assert!(delay >= base);
            assert!(delay < base + jitter_bound);
        }
    }
}
