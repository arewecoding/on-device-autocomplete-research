//! The `{name}` of `\begin` and `\end`, as a range over the sorted
//! environment table.

use super::{Automaton, Step, is_comment, plain_char};
use crate::grammar::ErrorKind;
use crate::{MathMode, Terminal};
use katex_catalog::{Environment, Placement, environments};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    /// Before the `{`.
    Start,
    Name,
    Done,
}

/// An environment name. The names in `lo..hi` all start with the `len`
/// characters read so far, so no text is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct EnvName {
    phase: Phase,
    display: bool,
    lo: u16,
    hi: u16,
    len: u8,
}

impl EnvName {
    /// The name after `\begin`.
    pub(crate) fn begin(mode: MathMode) -> Self {
        Self {
            phase: Phase::Start,
            display: mode == MathMode::Display,
            lo: 0,
            hi: u16::try_from(environments().len()).unwrap_or(u16::MAX),
            len: 0,
        }
    }

    /// The name after `\end`, which must be that of the open environment, an
    /// index into [`environments`].
    pub(crate) fn end(environment: u16, mode: MathMode) -> Self {
        Self {
            lo: environment,
            hi: environment.saturating_add(1),
            ..Self::begin(mode)
        }
    }

    /// Whether the `{` has been read and the `}` has not.
    pub(crate) fn in_braces(self) -> bool {
        self.phase == Phase::Name
    }

    /// The index of the environment, once the `}` has been read.
    pub(crate) fn environment(self) -> Option<u16> {
        // A shorter name sorts first, so `lo` is the exact match.
        (self.phase == Phase::Done).then_some(self.lo)
    }

    fn allows(self, environment: &Environment) -> bool {
        match environment.placement {
            Placement::Inline => true,
            Placement::DisplayOnly => self.display,
            Placement::Unrenderable => false,
        }
    }

    /// The names that are still possible, whatever the mode.
    fn range(self) -> &'static [Environment] {
        environments()
            .get(usize::from(self.lo)..usize::from(self.hi))
            .unwrap_or_default()
    }

    /// The shortest allowed name in the range, the first of equals.
    fn shortest(self) -> Option<&'static Environment> {
        self.range()
            .iter()
            .filter(|environment| self.allows(environment))
            .min_by_key(|environment| environment.name.len())
    }

    fn narrow(self, c: char) -> Result<Self, ErrorKind> {
        let unknown = ErrorKind::UnknownEnvironment;
        let byte = u8::try_from(c).map_err(|_| unknown)?;
        let at = usize::from(self.len);
        let matches = |e: &Environment| e.name.as_bytes().get(at) == Some(&byte);
        let range = self.range();
        let skipped = range.iter().position(matches).ok_or(unknown)?;
        let count = range
            .iter()
            .skip(skipped)
            .take_while(|e| matches(e))
            .count();
        let lo = self.lo + u16::try_from(skipped).map_err(|_| unknown)?;
        let next = Self {
            lo,
            hi: lo + u16::try_from(count).map_err(|_| unknown)?,
            len: self.len.checked_add(1).ok_or(unknown)?,
            ..self
        };
        match next.shortest() {
            Some(_) => Ok(next),
            None => Err(ErrorKind::DisplayOnly),
        }
    }
}

impl Automaton for EnvName {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if self.phase == Phase::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let unknown = ErrorKind::UnknownEnvironment;
        match (self.phase, terminal) {
            (Phase::Start, Terminal::Space) => {}
            (Phase::Start, Terminal::BeginGroup) => self.phase = Phase::Name,
            (Phase::Name, Terminal::EndGroup) => {
                let first = self.range().first().ok_or(unknown)?;
                if first.name.len() != usize::from(self.len) {
                    return Err(unknown);
                }
                if !self.allows(first) {
                    return Err(ErrorKind::DisplayOnly);
                }
                self.phase = Phase::Done;
                return Ok(Step::Done);
            }
            (Phase::Name, _) => *self = self.narrow(plain_char(terminal).ok_or(unknown)?)?,
            _ => return Err(unknown),
        }
        Ok(Step::Taken)
    }

    fn accepting(&self) -> bool {
        self.phase == Phase::Done
    }

    fn closing(&self, out: &mut String) {
        if self.phase == Phase::Done {
            return;
        }
        if self.phase == Phase::Start {
            out.push('{');
        }
        if let Some(environment) = self.shortest() {
            out.push_str(environment.name.get(usize::from(self.len)..).unwrap_or(""));
        }
        out.push('}');
    }
}

#[cfg(test)]
mod tests {
    use super::EnvName;
    use crate::MathMode;
    use crate::grammar::ErrorKind;
    use crate::grammar::literal::tests::{closing, complete, rejects, run, state};
    use katex_catalog::{Placement, environments};

    fn inline() -> EnvName {
        EnvName::begin(MathMode::Inline)
    }

    #[test]
    fn every_name_and_prefix() {
        for (mode, display) in [(MathMode::Inline, false), (MathMode::Display, true)] {
            for (index, environment) in environments().iter().enumerate() {
                let allowed = environment.placement == Placement::Inline
                    || (display && environment.placement == Placement::DisplayOnly);
                let source = format!("{{{}}}", environment.name);
                assert_eq!(complete(EnvName::begin(mode), &source), allowed, "{source}");
                if !allowed {
                    continue;
                }
                for end in 1..source.len() {
                    let prefix = &source[..end];
                    let done = format!("{prefix}{}", closing(EnvName::begin(mode), prefix));
                    assert!(complete(EnvName::begin(mode), &done), "{prefix} {done}");
                }
                let index = u16::try_from(index).unwrap_or(u16::MAX);
                assert_eq!(
                    state(EnvName::begin(mode), &source).environment(),
                    Some(index)
                );
                assert!(complete(EnvName::end(index, mode), &source));
                assert_eq!(closing(EnvName::end(index, mode), ""), source);
            }
        }
    }

    #[test]
    fn rejections_and_closers() {
        for source in [
            "{ matrix",
            "{matrix ",
            "{x",
            "{}",
            "{ma}",
            "m",
            "{matrix**",
            "{{",
            "{m$",
            "{m\\\\",
        ] {
            assert!(rejects(inline(), source), "{source}");
        }
        assert_eq!(run(inline(), "{align}"), Err(ErrorKind::DisplayOnly));
        assert_eq!(run(inline(), "{equ"), Err(ErrorKind::DisplayOnly));
        assert_eq!(closing(inline(), "{al"), "igned}");
        assert_eq!(closing(inline(), "{matrix"), "}");
        assert_eq!(closing(EnvName::begin(MathMode::Display), "{al"), "ign}");
        assert_eq!(closing(EnvName::begin(MathMode::Display), ""), "{CD}");
        // `\end` takes only the open environment.
        let matrix = state(inline(), "{matrix}").environment().unwrap_or(0);
        assert!(rejects(EnvName::end(matrix, MathMode::Inline), "{matrix*"));
        assert!(rejects(EnvName::end(matrix, MathMode::Inline), "{p"));
    }
}
