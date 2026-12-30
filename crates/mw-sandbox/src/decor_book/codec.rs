//! 署名成书长度前缀 UTF-8 编解码实现。

use super::{
    validate_metadata, validate_page_text, BookError, CopyGeneration, SignedBook,
    MAX_BOOK_AUTHOR_CHARS, MAX_BOOK_PAGES, MAX_BOOK_TITLE_CHARS,
};

const BOOK_MAGIC: &str = "MWBOOK1";

pub(super) fn encode_signed_book(book: &SignedBook) -> String {
    let mut out = format!("{BOOK_MAGIC}\ngen:{}\n", book.generation().code());
    push_field(&mut out, "title", book.title());
    push_field(&mut out, "author", book.author());
    out.push_str(&format!("pages:{}\n", book.pages().len()));
    for page in book.pages() {
        push_field(&mut out, "page", page);
    }
    out
}

pub(super) fn decode_signed_book(raw: &str) -> Result<SignedBook, BookError> {
    let mut rest = raw
        .strip_prefix(BOOK_MAGIC)
        .and_then(|s| s.strip_prefix('\n'))
        .ok_or(BookError::InvalidEncoding("bad header"))?;
    let gen_line = take_line(&mut rest)?;
    let gen_code: u8 = gen_line
        .strip_prefix("gen:")
        .ok_or(BookError::InvalidEncoding("missing gen"))?
        .parse()
        .map_err(|_| BookError::InvalidEncoding("bad gen"))?;
    let generation = CopyGeneration::from_code(gen_code)?;
    let title = take_field(&mut rest, "title")?;
    let author = take_field(&mut rest, "author")?;
    validate_metadata(&title, MAX_BOOK_TITLE_CHARS, true)?;
    validate_metadata(&author, MAX_BOOK_AUTHOR_CHARS, false)?;
    let count_line = take_line(&mut rest)?;
    let count: usize = count_line
        .strip_prefix("pages:")
        .ok_or(BookError::InvalidEncoding("missing pages"))?
        .parse()
        .map_err(|_| BookError::InvalidEncoding("bad page count"))?;
    if count == 0 {
        return Err(BookError::InvalidEncoding("empty book"));
    }
    if count > MAX_BOOK_PAGES {
        return Err(BookError::TooManyPages {
            got: count,
            max: MAX_BOOK_PAGES,
        });
    }
    let mut pages = Vec::with_capacity(count);
    for idx in 0..count {
        let page = take_field(&mut rest, "page")?;
        validate_page_text(idx, &page)?;
        pages.push(page);
    }
    if !rest.is_empty() {
        return Err(BookError::InvalidEncoding("trailing data"));
    }
    Ok(SignedBook::from_parts(title, author, pages, generation))
}

fn push_field(out: &mut String, label: &str, value: &str) {
    out.push_str(&format!("{label}:{}:{value}\n", value.len()));
}

fn take_line<'a>(rest: &mut &'a str) -> Result<&'a str, BookError> {
    let (line, tail) = rest
        .split_once('\n')
        .ok_or(BookError::InvalidEncoding("unexpected eof"))?;
    *rest = tail;
    Ok(line)
}

fn take_field(rest: &mut &str, label: &str) -> Result<String, BookError> {
    let prefix = rest
        .strip_prefix(label)
        .and_then(|s| s.strip_prefix(':'))
        .ok_or(BookError::InvalidEncoding("bad field label"))?;
    let (len_str, after_len) = prefix
        .split_once(':')
        .ok_or(BookError::InvalidEncoding("bad field length"))?;
    let byte_len: usize = len_str
        .parse()
        .map_err(|_| BookError::InvalidEncoding("invalid byte len"))?;
    let value = after_len
        .get(..byte_len)
        .ok_or(BookError::InvalidEncoding("truncated field"))?;
    let tail = after_len
        .get(byte_len..)
        .and_then(|s| s.strip_prefix('\n'))
        .ok_or(BookError::InvalidEncoding("missing field newline"))?;
    *rest = tail;
    Ok(value.to_string())
}
