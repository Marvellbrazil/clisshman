use super::resolve_session;
use crate::{
    cli::{ListArgs, TunnelListArgs},
    model::{normalize_tags, Registry, Session, Tunnel},
};
use std::collections::HashMap;

fn compare_ids(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        _ => a.cmp(b),
    }
}

pub fn filtered(registry: &Registry, filters: &ListArgs) -> Vec<Session> {
    let tags = normalize_tags(&filters.tags);
    let mut sessions: Vec<_> = registry
        .sessions
        .iter()
        .filter(|s| {
            filters.group.as_ref().is_none_or(|g| {
                s.group
                    .as_deref()
                    .unwrap_or("")
                    .eq_ignore_ascii_case(g.trim())
            }) && filters
                .name
                .as_ref()
                .is_none_or(|v| s.name.to_lowercase().contains(&v.trim().to_lowercase()))
                && filters
                    .host
                    .as_ref()
                    .is_none_or(|v| s.host.to_lowercase().contains(&v.trim().to_lowercase()))
                && filters
                    .username
                    .as_ref()
                    .is_none_or(|v| s.user.to_lowercase().contains(&v.trim().to_lowercase()))
                && filters.port.is_none_or(|v| s.port == v)
                && (!filters.favorites || s.favorite)
                && (!filters.recent || s.last_connect_attempt_at.is_some())
                && tags
                    .iter()
                    .all(|v| s.tags.iter().any(|t| t.to_lowercase() == v.to_lowercase()))
        })
        .cloned()
        .collect();
    sessions.sort_by(|a, b| {
        if filters.recent {
            b.last_connect_attempt_at
                .cmp(&a.last_connect_attempt_at)
                .then_with(|| a.id.cmp(&b.id))
        } else {
            compare_ids(&a.id, &b.id)
        }
    });
    if let Some(limit) = filters.limit {
        sessions.truncate(limit as usize);
    }
    sessions
}

pub fn filtered_tunnels(
    registry: &Registry,
    filters: &TunnelListArgs,
) -> Result<Vec<Tunnel>, String> {
    let session_id = filters
        .session
        .as_deref()
        .map(|target| {
            resolve_session(registry, target, filters.group.as_deref()).map(|s| s.id.as_str())
        })
        .transpose()?;
    let groups: HashMap<&str, Option<&str>> = registry
        .sessions
        .iter()
        .map(|s| (s.id.as_str(), s.group.as_deref()))
        .collect();
    let mut tunnels: Vec<_> = registry
        .tunnels
        .iter()
        .filter(|t| {
            session_id.is_none_or(|id| t.session_id == id)
                && (filters.session.is_some()
                    || filters.group.as_ref().is_none_or(|g| {
                        groups
                            .get(t.session_id.as_str())
                            .and_then(|group| *group)
                            .unwrap_or("")
                            .eq_ignore_ascii_case(g.trim())
                    }))
                && filters
                    .name
                    .as_ref()
                    .is_none_or(|v| t.name.to_lowercase().contains(&v.trim().to_lowercase()))
                && filters.kind.is_none_or(|k| t.kind == k)
        })
        .cloned()
        .collect();
    tunnels.sort_by(|a, b| compare_ids(&a.id, &b.id));
    Ok(tunnels)
}

pub fn fuzzy_score(value: &str, query: &str) -> Option<usize> {
    let value = value.to_lowercase();
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    if value == query {
        return Some(0);
    }
    if let Some(position) = value.find(&query) {
        return Some(1 + position);
    }
    let mut remaining = query.chars();
    let mut wanted = remaining.next()?;
    let mut score = 100;
    for (position, character) in value.chars().enumerate() {
        if character == wanted {
            score += position;
            match remaining.next() {
                Some(next) => wanted = next,
                None => return Some(score),
            }
        }
    }
    None
}

pub fn ranked(sessions: Vec<Session>, query: &str) -> Vec<Session> {
    let mut scored: Vec<_> = sessions
        .into_iter()
        .filter_map(|s| {
            let fields = [
                s.name.clone(),
                s.group.clone().unwrap_or_default(),
                s.host.clone(),
                s.user.clone(),
                s.tags.join(" "),
            ];
            fields
                .iter()
                .filter_map(|field| fuzzy_score(field, query))
                .min()
                .map(|score| (score, s))
        })
        .collect();
    scored.sort_by(|(score_a, a), (score_b, b)| {
        score_a
            .cmp(score_b)
            .then_with(|| b.favorite.cmp(&a.favorite))
            .then_with(|| b.last_connect_attempt_at.cmp(&a.last_connect_attempt_at))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    scored.into_iter().map(|(_, s)| s).collect()
}
