//! Literal blocks keep their lines. In a folded block each blank line
//! contributes one LF and adjacent nonempty lines share a space.
const WIDTH: usize = 100;

/// A wider delimiter is recognized only before a line break. Six quotes
/// always denote an empty triple-quoted string, even at the end of a line.
pub(super) fn delimiter(quoted: &str) -> &str {
    let count = quoted.bytes().take_while(|&b| b == b'"').count();
    let width = if count != 6 && quoted[count..].starts_with(['\n', '\r']) {
        count
    } else {
        3
    };
    &quoted[..width]
}

pub(super) fn read(text: &str, folded: bool) -> String {
    let Some(body) = text
        .strip_prefix("\r\n")
        .or_else(|| text.strip_prefix('\n'))
    else {
        return text.into();
    };
    let Some((lines, indent)) = body.rsplit_once('\n') else {
        return body.into();
    };
    if !indent.trim().is_empty() {
        return body.into();
    }
    let mut result = String::with_capacity(lines.len());
    let mut join = false;
    for (index, line) in lines.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let line = line.strip_prefix(indent).unwrap_or(line);
        if folded {
            if line.is_empty() {
                result.push('\n');
                join = false;
                continue;
            }
            if join {
                result.push(' ');
            }
            join = true;
        } else if index != 0 {
            result.push('\n');
        }
        result.push_str(line);
    }
    result
}

/// Fold one long paragraph where it has a safe place to break. Other text with
/// a line break becomes a literal block, so an empty line is always in the value.
pub(super) fn write(out: &mut String, text: &str, depth: usize) -> bool {
    let indent = (depth + 1) * 4;
    let width = WIDTH.saturating_sub(indent).max(40);
    let multiline = text.contains('\n');
    if (!multiline && text.len() <= width) || text.contains('\r') {
        return false;
    }
    let paragraph = text.strip_suffix('\n').unwrap_or(text);
    let fold = paragraph.len() > width
        && !paragraph.contains('\n')
        && !text.contains("\"\"\"")
        && !text.starts_with("#!")
        && !text.contains("```")
        && !text.contains("<<")
        && !text.contains("\\\n")
        && split(paragraph, width).is_some();
    if !multiline && !fold {
        return false;
    }

    let pad = " ".repeat(indent);
    let longest = text.split(|c| c != '"').map(str::len).max().unwrap_or(0);
    // Six quotes always mean an empty string.
    let fence = "\"".repeat(match longest {
        0..=2 => 3,
        5 => 7,
        _ => longest + 1,
    });
    if fold {
        out.push('>');
    }
    out.push_str(&fence);
    out.push('\n');
    for mut line in text.split('\n') {
        while fold
            && line.len() > width
            && let Some(at) = split(line, width)
        {
            out.push_str(&pad);
            out.push_str(&line[..at]);
            out.push('\n');
            line = &line[at + 1..];
        }
        if !line.is_empty() {
            out.push_str(&pad);
            out.push_str(line);
        }
        out.push('\n');
    }
    out.push_str(&pad);
    out.push_str(&fence);
    true
}

// Only ordinary spaces between words can fold. Keep a quoted fragment,
// expression or code span intact even when it runs past the right margin.
fn split(line: &str, width: usize) -> Option<usize> {
    if line.starts_with(char::is_whitespace) || line.contains("{%") || line.contains("{#") {
        return None;
    }
    let mut quote = None;
    let mut escaped = false;
    let mut depth = 0_usize;
    let mut space = None;
    let mut boundary = true;
    for (column, (at, ch)) in line.char_indices().enumerate() {
        if column >= width && space.is_some() && ch != ' ' {
            return space;
        }
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
        } else {
            match ch {
                '`' | '"' => quote = Some(ch),
                '\'' if boundary || depth > 0 => quote = Some(ch),
                '{' | '[' | '(' => depth += 1,
                '}' | ']' | ')' => depth = depth.saturating_sub(1),
                ' ' if depth == 0
                    && !boundary
                    && line[at + 1..].starts_with(|c: char| !c.is_whitespace()) =>
                {
                    if column >= width {
                        return space.or(Some(at));
                    }
                    space = Some(at);
                }
                _ => {}
            }
        }
        boundary = ch.is_whitespace();
    }
    None
}
