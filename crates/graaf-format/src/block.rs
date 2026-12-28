//! Literal blocks keep their lines. In a folded block each blank line
//! contributes one LF and adjacent nonempty lines share a space.
const WIDTH: usize = 100;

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

/// Emit a block only when there is a hard break or at least one safe fold.
pub(super) fn write(out: &mut String, text: &str, depth: usize) -> bool {
    let indent = (depth + 1) * 4;
    let width = WIDTH.saturating_sub(indent).max(40);
    let multiline = text.contains('\n');
    if (!multiline && text.len() <= width) || text.contains('\r') || text.contains("\"\"\"") {
        return false;
    }

    // Keep formatted data, control blocks and verbatim examples as written.
    let prose = !text.contains("{%")
        && !text.contains("{#")
        && !text.contains("```")
        && !text.starts_with("#!")
        && !text.contains("\\\n")
        && !text
            .lines()
            .any(|line| line.starts_with(char::is_whitespace))
        && !(text.contains("{{") && text.trim_end_matches('\n').contains('\n'));
    let fold = prose
        && text
            .lines()
            .any(|line| line.len() > width && split(line, width).is_some());
    if !multiline && !fold {
        return false;
    }

    let pad = " ".repeat(indent);
    out.push_str(if fold { ">\"\"\"\n" } else { "\"\"\"\n" });
    for (i, mut line) in text.split('\n').enumerate() {
        if fold {
            if i != 0 {
                out.push('\n');
            }
            if line.is_empty() {
                continue;
            }
            while line.len() > width {
                let Some(at) = split(line, width) else { break };
                out.push_str(&pad);
                out.push_str(&line[..at]);
                out.push('\n');
                line = &line[at + 1..];
            }
        }
        if !line.is_empty() {
            out.push_str(&pad);
            out.push_str(line);
        }
        out.push('\n');
    }
    out.push_str(&pad);
    out.push_str("\"\"\"");
    true
}

// Only ordinary spaces between words can fold. Keep a quoted fragment,
// expression or code span intact even when it runs past the right margin.
fn split(line: &str, width: usize) -> Option<usize> {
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
