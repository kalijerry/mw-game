//! 纯底座书面成书规则：书与笔草稿编辑、页数/字数/字符校验、署名锁定与复刻世代。
//!
//! 采用确定性长度前缀 UTF-8 编解码格式，零额外依赖，支持单页多行文本无损往返。

mod codec;
mod validate;

pub(crate) use validate::validate_metadata;
pub use validate::{
    validate_page_text, BookError, MAX_BOOK_AUTHOR_CHARS, MAX_BOOK_PAGES, MAX_BOOK_TITLE_CHARS,
    MAX_PAGE_CHARS,
};

/// 成书复刻世代。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CopyGeneration {
    /// 原稿（世代 0）。
    Original = 0,
    /// 原稿复刻本（世代 1）。
    FirstCopy = 1,
    /// 二次复刻本（世代 2，不可再复刻）。
    SecondCopy = 2,
}

impl CopyGeneration {
    /// 由编码数字解析复刻世代。
    pub const fn from_code(code: u8) -> Result<Self, BookError> {
        match code {
            0 => Ok(Self::Original),
            1 => Ok(Self::FirstCopy),
            2 => Ok(Self::SecondCopy),
            _ => Err(BookError::InvalidEncoding("unknown copy generation")),
        }
    }
    /// 获取复刻世代数字编码（`0`/`1`/`2`）。
    pub const fn code(self) -> u8 {
        self as u8
    }
    /// 计算一次复刻后的新世代；二次复刻本不可再复刻。
    pub const fn next(self) -> Result<Self, BookError> {
        match self {
            Self::Original => Ok(Self::FirstCopy),
            Self::FirstCopy => Ok(Self::SecondCopy),
            Self::SecondCopy => Err(BookError::CopyLimitReached),
        }
    }
}

/// 书与笔草稿：可自由增删改页，装订署名后转为不可编辑的 [`SignedBook`]。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftBook {
    pages: Vec<String>,
}

impl Default for DraftBook {
    fn default() -> Self {
        Self {
            pages: vec![String::new()],
        }
    }
}

impl DraftBook {
    /// 创建包含 1 张空白页的新草稿。
    pub fn new() -> Self {
        Self::default()
    }
    /// 当前总页数。
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
    /// 读取指定页正文。
    pub fn page(&self, index: usize) -> Option<&str> {
        self.pages.get(index).map(String::as_str)
    }
    /// 草稿未锁定，允许编辑。
    pub fn is_locked(&self) -> bool {
        false
    }
    /// 覆写指定页正文。
    pub fn set_page(&mut self, index: usize, text: impl Into<String>) -> Result<(), BookError> {
        if index >= self.pages.len() {
            return Err(BookError::PageOutOfBounds {
                page: index,
                total: self.pages.len(),
            });
        }
        let text = text.into();
        validate_page_text(index, &text)?;
        self.pages[index] = text;
        Ok(())
    }
    /// 在末尾追加新页并返回其下标。
    pub fn append_page(&mut self, text: impl Into<String>) -> Result<usize, BookError> {
        if self.pages.len() >= MAX_BOOK_PAGES {
            return Err(BookError::TooManyPages {
                got: self.pages.len() + 1,
                max: MAX_BOOK_PAGES,
            });
        }
        let text = text.into();
        let index = self.pages.len();
        validate_page_text(index, &text)?;
        self.pages.push(text);
        Ok(index)
    }
    /// 移除指定页；若仅剩 1 页则清空为 `""` 并保留单页结构。
    pub fn remove_page(&mut self, index: usize) -> Result<String, BookError> {
        if index >= self.pages.len() {
            return Err(BookError::PageOutOfBounds {
                page: index,
                total: self.pages.len(),
            });
        }
        if self.pages.len() == 1 {
            return Ok(std::mem::take(&mut self.pages[0]));
        }
        Ok(self.pages.remove(index))
    }
    /// 装订署名，校验书名/作者与全部页面后生成锁定编辑的 [`SignedBook`]。
    pub fn sign(
        self,
        title: impl Into<String>,
        author: impl Into<String>,
    ) -> Result<SignedBook, BookError> {
        let title = title.into();
        let author = author.into();
        validate_metadata(&title, MAX_BOOK_TITLE_CHARS, true)?;
        validate_metadata(&author, MAX_BOOK_AUTHOR_CHARS, false)?;
        for (idx, page) in self.pages.iter().enumerate() {
            validate_page_text(idx, page)?;
        }
        Ok(SignedBook::from_parts(
            title,
            author,
            self.pages,
            CopyGeneration::Original,
        ))
    }
}

/// 署名成书：装订后锁定编辑，支持有限次复刻（原稿 -> 复刻 -> 二次复刻）与无损编解码。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedBook {
    title: String,
    author: String,
    pages: Vec<String>,
    generation: CopyGeneration,
}

impl SignedBook {
    pub(crate) fn from_parts(
        title: String,
        author: String,
        pages: Vec<String>,
        generation: CopyGeneration,
    ) -> Self {
        Self {
            title,
            author,
            pages,
            generation,
        }
    }
    /// 书名。
    pub fn title(&self) -> &str {
        &self.title
    }
    /// 署名作者。
    pub fn author(&self) -> &str {
        &self.author
    }
    /// 全部页内容只读切片。
    pub fn pages(&self) -> &[String] {
        &self.pages
    }
    /// 读取指定页。
    pub fn page(&self, index: usize) -> Option<&str> {
        self.pages.get(index).map(String::as_str)
    }
    /// 总页数。
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
    /// 当前复刻世代。
    pub fn generation(&self) -> CopyGeneration {
        self.generation
    }
    /// 成书已署名装订，始终锁定编辑。
    pub fn is_locked(&self) -> bool {
        true
    }
    /// 拒绝修改已署名成书。
    pub fn try_edit_page(&mut self, _index: usize, _text: &str) -> Result<(), BookError> {
        Err(BookError::BookLocked)
    }
    /// 工作台复刻成书：世代递增 1；二次复刻本不可再复刻。
    pub fn duplicate(&self) -> Result<Self, BookError> {
        let next_gen = self.generation.next()?;
        Ok(Self::from_parts(
            self.title.clone(),
            self.author.clone(),
            self.pages.clone(),
            next_gen,
        ))
    }
    /// 将署名成书编码为长度前缀 UTF-8 文本，可无损保留页内换行与中文。
    pub fn encode(&self) -> String {
        codec::encode_signed_book(self)
    }
    /// 从 [`Self::encode`] 文本解码并完整校验世代、书名、作者、页数与字符合法性。
    pub fn decode(raw: &str) -> Result<Self, BookError> {
        codec::decode_signed_book(raw)
    }
}
