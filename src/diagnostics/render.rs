use std::fmt;

use unicode_width::UnicodeWidthChar;

use crate::source::{FileId, SourceFile, SourceMap};
use crate::diagnostics::{Diagnostic, Label};


fn render_diagnostic(f: &mut impl fmt::Write, diag: &Diagnostic, src: &SourceMap) -> fmt::Result {
    writeln!(f, "{}: {}", diag.severity, diag.message)?;
    
    let groups = group_labels(&diag.labels, src);

    let line_num_width = groups.iter()
        .filter_map(|g| g.end_line.checked_ilog10())
        .max()
        .unwrap_or(0) as usize + 1;

    for group in groups {
        let src = src.get_file(group.file);
        render_snippet(f, group.start_line, group.end_line, &group.labels, src, line_num_width)?;
    }

    render_footer(f, &diag.notes, &diag.help, line_num_width)?;
    Ok(())
}

struct SourceGroup<'a> {
    file: FileId,
    start_line: usize,
    end_line: usize,
    labels: Vec<&'a Label>
}

fn group_labels<'a>(labels: &'a [Label], src: &SourceMap) -> Vec<SourceGroup<'a>> {
    let mut labels: Vec<_> = labels.iter().collect();
    labels.sort_by_key(|l| l.span);

    let mut groups: Vec<SourceGroup<'_>> = Vec::with_capacity(labels.len());
    for label in labels {
        let Some((start_line, end_line)) = src.get_lines(label.span) else {
            continue;
        };

        match groups.last_mut() {
            Some(group) if group.file == label.span.file && group.end_line >= start_line => {
                group.start_line = group.start_line.min(start_line);
                group.end_line = group.end_line.max(end_line);
                group.labels.push(label);
            }
            _ => {
                groups.push(SourceGroup {
                    file: label.span.file,
                    start_line,
                    end_line,
                    labels: vec![label]
                });
            }
        };
    }

    groups
}

fn render_snippet(f: &mut impl fmt::Write, start_line: usize, end_line: usize, labels: &[&Label], src: &SourceFile, line_num_width: usize) -> fmt::Result {    
    let primary_label = labels.iter()
        .copied()
        .find(|l| l.is_primary())
        .unwrap_or(labels[0]);

    let (primary_line, primary_col) = src.lookup_file_pos(primary_label.span.lo).ok_or(fmt::Error)?;

    writeln!(f, " {:>line_num_width$}--> {}:{}:{}", "",
        src.name(),
        primary_line,
        primary_col + 1,
    )?;

    write_margin(f, None, line_num_width, '|')?;
    writeln!(f)?;

    let ml_labels: Vec<_> = labels.iter()
        .copied()
        .filter(|l| src.line_start(l.span.hi).is_some_and(|x| x > l.span.lo))
        .collect();

    for line in start_line..=end_line {
        let line_bounds = src.line_bounds(line).ok_or(fmt::Error)?;

        let mut relevant_labels: Vec<_> = labels.iter()
            .copied()
            .filter_map(|l| {
                let is_start = line_bounds.contains(&l.span.lo);
                let is_end = line_bounds.contains(&(l.span.hi - 1));

                if !is_start && !is_end { return None; }
                let byte_pos = if is_start { l.span.lo } else { l.span.hi };
                let col = byte_pos - line_bounds.start;
                Some((l, col, is_end && !is_start))
            })
            .collect();
        relevant_labels.sort_by_key(|(_, c, _)| *c);

        // text

        write_margin(f, Some(line + 1), line_num_width, '|')?;
        render_gutter(f, &ml_labels, line_bounds.start, None)?;

        let line_text = src.get_line(line).ok_or(fmt::Error)?;
        for (c, w) in char_widths(line_text) {
            if c.is_whitespace() {
                write!(f, "{:>width$}", "", width=w)?;
            } else {
                write!(f, "{c}")?;
            }
        }
        writeln!(f)?;

        // labels

        for (row, label) in relevant_labels.iter().enumerate() {
            write_margin(f, None, line_num_width, '|')?;
            render_gutter(f, &ml_labels, line_bounds.start, Some(label.0))?;

            writeln!(f)?;
        }
    }

    write_margin(f, None, line_num_width, '|')?;
    writeln!(f)?;
    Ok(())
}

fn char_widths(text: &str) -> impl Iterator<Item = (char, usize)> {
    let mut col = 0;
    let mut escp = false; 

    text.chars().map(move |c| {
        let w = match (escp, c) {
            (false, '\t') => 4 - col % 4,
            (false, '\x1b') => { escp = true; 0 },
            (false, c) => c.width().unwrap_or(0),
            
            (true, 'm') => { escp = false; 0 },
            (true, _) => 0,
        };
        col += w;
        (c, w)
    })
}

fn render_gutter(f: &mut impl fmt::Write, ml_labels: &[&Label], line_start: u32, row_label: Option<&Label>) -> fmt::Result {
    if ml_labels.is_empty() { return Ok(()); }

    for (col, &label) in ml_labels.iter().enumerate() {
        if row_label.is_some_and(|row| std::ptr::eq(label, row)) {
            if label.span.lo >= line_start {
                write!(f, ",-")?;
            } else {
                write!(f, "`-")?;
            }

            for _ in col..ml_labels.len() {
                write!(f, "--")?;
            }

            break;
        }
        

        if label.span.lo < line_start && label.span.hi >= line_start {
            write!(f, "| ")?;
        } else {
            write!(f, "  ")?;
        }
    }

    Ok(())
}

fn render_footer(f: &mut impl fmt::Write, notes: &[String], help: &[String], line_num_width: usize) -> fmt::Result {
    let mut write_supplementary = |prefix: &str, text: &str| {
        let mut lines = text.split('\n');
        if let Some(line) = lines.next() {
            write_margin(f, None, line_num_width, '=')?;
            writeln!(f, "{prefix}: {line}")?;
        }
        for line in lines {
            write_margin(f, None, line_num_width, ' ')?;
            writeln!(f, "{:>pad$}  {line}", "", pad=prefix.len())?;
        }
        Ok(())
    };

    for note in notes {
        write_supplementary("note", note)?;
    }

    for help in help {
        write_supplementary("help", help)?;
    }

    Ok(())
}

fn write_margin(f: &mut impl fmt::Write, line_num: Option<usize>, line_num_width: usize, border: char) -> fmt::Result {
    if let Some(n) = line_num {
        write!(f, " {:>line_num_width$} {border} ", n)
    } else {
        write!(f, " {:>line_num_width$} {border} ", "")
    }
}


#[test]
fn test_multiple() {
    use crate::source::Span;
    use crate::diagnostics::Severity;

    let mut sm = SourceMap::new();
    let health = sm.add_file("health.state", "\
1 \n 2 \n 3 \n 4 \n 5 \n 6 \n 7 \n 8 \n 9 \n 10 \n 11 \n 12 \n 13 \n 14 \n 15 \n 16
no, dying is not an option.
why are you even thinking that?
is it because you hate yourself?
maybe you should do something?
you hypocrite.
    ");

    let attempt = sm.add_file("attempt.kms", "\
1 \n 2 \n 3 \n 4 \n 5 \n 6 \n 7 \n 8 \n 9 \n 10 \n 11 \n 12
no, actually I did not attempt it yet
and I'm not planning to.
this is very normal source code.
    ");

    let diag = Diagnostic::new(Severity::Warning, "you are not doing fine")
        .with_label(Label::primary(Span::new(  105 - 16, 105 - 16 + 92 - 3, health)).with_message("this is a multi-line label"))
        .with_label(Label::primary(Span::new(  114 - 17, 114 - 17 +  3,     health)).with_message("actually, why?"))
        .with_label(Label::secondary(Span::new(118 - 17, 118 - 17 +  3,     health)).with_message("this is a word"))
        .with_label(Label::secondary(Span::new(126 - 17, 126 - 17 +  4,     health)).with_message("this also is a word"))
        .with_label(Label::secondary(Span::new(118 - 17, 118 - 17 + 26,     health)).with_message("this is part of a sentence"))
        .with_label(Label::secondary(Span::new( 61 - 12,  61 - 12 + 97 - 2, attempt)))
        .with_label(Label::secondary(Span::new( 61 - 12,  61 - 12 + 97 - 2, attempt)))
        .with_note("please get help")
        .with_help("actual professional help,\nI mean it.");

    let mut s = String::new();
    render_diagnostic(&mut s, &diag, &sm).unwrap();
    println!("{s}");

    println!("expected message:
warning: you are not doing fine
   --> health.state:17:21
    |
 17 |   no, dying is not an option.
    | ,---------------------^
 18 | | why are you even thinking that?
    | | ^^^ ---     ----                        
    | | |   |-------|-----------------
    | | |   |  |    `------------------- this also is a word
    | | |   |  |                         
    | | |   |  `------------------------ this is part of a sentence
    | | |   |                           
    | | |   `--------------------------- this is a word
    | | |                                
    | | `-------------------------------- actually, why?
    : |
 20 | | maybe you should do something?
    | |----------------^
    | |
    | `--- this is a multi-line label
    |
   --> attempt.kms:13:1
    | 
 13 |     no, actually I did not attempt it yet
    | ,---^
    | | ,-^
    : | |
 15 | | | this is very normal source code.
    | | | |^^^                           ^
    | | | `- this is a label
    | | `--------------------------------^
    | `----------------------------------^
    |
    = note: please get help
    = help: actual professional help,
            I mean it.
");

    // todo!("{:?}", diag)
}
