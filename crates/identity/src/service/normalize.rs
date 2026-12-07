pub fn normalize_username(username: &str) -> String {
    username.trim().to_lowercase().to_string()
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase().to_string()
}

/// 搜索关键词：trim 后空串视为不筛。
pub fn normalize_keyword(keyword: Option<String>) -> Option<String> {
    keyword
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
