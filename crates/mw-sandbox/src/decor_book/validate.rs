//! 书面成书错误类型与页内/元数据校验规则。

/// 单本成书或草稿最大页数。
pub const MAX_BOOK_PAGES: usize = 100;
/// 单页最大字符数（按 Unicode 标量值计）。
pub const MAX_PAGE_CHARS: usize = 256;
/// 书名最大字符数。
pub const MAX_BOOK_TITLE_CHARS: usize = 32;
/// 署名作者最大字符数。
pub const MAX_BOOK_AUTHOR_CHARS: usize = 32;

/// 书与笔及署名成书规则错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookError {
    /// 超过最大页数上限。
    TooManyPages {
        /// 实际页数。
        got: usize,
        /// 允许上限。
        max: usize,
    },
    /// 单页字符数超过上限。
    PageTooLong {
        /// 页下标（从 0 开始）。
        page: usize,
        /// 实际字符数。
        chars: usize,
        /// 允许上限。
        max: usize,
    },
    /// 页内出现非法控制字符（仅允许换行符 `\n`）。
    InvalidControlChar {
        /// 页下标（从 0 开始）。
        page: usize,
        /// 非法字符。
        ch: char,
    },
    /// 页码越界。
    PageOutOfBounds {
        /// 请求页下标（从 0 开始）。
        page: usize,
        /// 当前总页数。
        total: usize,
    },
    /// 书名为空或全为空白。
    TitleEmpty,
    /// 书名超长。
    TitleTooLong {
        /// 实际字符数。
        chars: usize,
        /// 允许上限。
        max: usize,
    },
    /// 作者署名为空或全为空白。
    AuthorEmpty,
    /// 作者署名超长。
    AuthorTooLong {
        /// 实际字符数。
        chars: usize,
        /// 允许上限。
        max: usize,
    },
    /// 署名时包含非法控制字符。
    InvalidMetadataChar(char),
    /// 尝试编辑已署名锁定的成书。
    BookLocked,
    /// 达到二次复刻上限，禁止继续复刻。
    CopyLimitReached,
    /// 编解码格式非法。
    InvalidEncoding(&'static str),
}

/// 校验单页正文字符数与控制字符（仅允许 `\n`）。
pub fn validate_page_text(page: usize, text: &str) -> Result<(), BookError> {
    let chars = text.chars().count();
    if chars > MAX_PAGE_CHARS {
        return Err(BookError::PageTooLong {
            page,
            chars,
            max: MAX_PAGE_CHARS,
        });
    }
    if let Some(ch) = text.chars().find(|c| c.is_control() && *c != '\n') {
        return Err(BookError::InvalidControlChar { page, ch });
    }
    Ok(())
}

pub(crate) fn validate_metadata(value: &str, max: usize, is_title: bool) -> Result<(), BookError> {
    if value.trim().is_empty() {
        return Err(if is_title {
            BookError::TitleEmpty
        } else {
            BookError::AuthorEmpty
        });
    }
    let chars = value.chars().count();
    if chars > max {
        return Err(if is_title {
            BookError::TitleTooLong { chars, max }
        } else {
            BookError::AuthorTooLong { chars, max }
        });
    }
    if let Some(ch) = value.chars().find(|c| c.is_control()) {
        return Err(BookError::InvalidMetadataChar(ch));
    }
    Ok(())
}
