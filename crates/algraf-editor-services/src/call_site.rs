//! Tolerant cursor analysis for incomplete calls. Keep offsets in UTF-8 here.
use algraf_syntax::{tokenize, TokenKind};

#[derive(Debug, Default)]
pub(crate) struct CallSite {
    pub name: String,
    pub derive: bool,
    pub key: Option<String>,
    pub index: usize,
    pub keys: Vec<String>,
    pub input: Option<String>,
    pub split: bool,
}

pub(crate) fn call_site(text: &str, offset: usize) -> Option<CallSite> {
    let tokens = tokenize(text.get(..offset.min(text.len()))?).tokens;
    let kinds: Vec<_> = tokens
        .iter()
        .map(|token| &token.kind)
        .filter(|kind| !kind.is_trivia())
        .collect();
    let mut stack: Vec<Option<CallSite>> = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        use TokenKind::*;
        let prefix = &kinds[..i];
        match kind {
            LParen => {
                let [.., Ident(name)] = prefix else {
                    stack.push(None);
                    continue;
                };
                let (derive, input) = match prefix {
                    [.., Ident(d), _, Ident(from), Ident(source), Equal, _]
                        if d == "Derive" && from == "from" =>
                    {
                        (true, Some(source.clone()))
                    }
                    [.., Ident(d), _, Equal, _] if d == "Derive" => (true, None),
                    _ => (false, None),
                };
                let parent = stack.iter().rev().flatten().next();
                use algraf_semantics::registry::transforms::{transform, Role};
                let split = matches!(transform(name).map(|def|def.role),
                    Some(Role::Nested{parent:owner,key}) if parent.is_some_and(|p|
                        p.derive && p.name == owner.display_name() && p.key.as_deref()==Some(key)));
                let input = if split {
                    parent.and_then(|p| p.input.clone())
                } else {
                    input
                };
                stack.push(Some(CallSite {
                    name: name.clone(),
                    derive,
                    input,
                    split,
                    ..Default::default()
                }));
            }
            LBracket => stack.push(None),
            RParen | RBracket => {
                stack.pop();
            }
            Comma => {
                if let Some(Some(site)) = stack.last_mut() {
                    site.index += 1;
                    site.key = None;
                }
            }
            Colon => {
                if let (Some(Some(site)), [.., Ident(key)]) = (stack.last_mut(), prefix) {
                    site.key = Some(key.clone());
                    site.keys.push(key.clone());
                }
            }
            _ => {}
        }
    }
    stack.into_iter().rev().flatten().next()
}

impl CallSite {
    pub(crate) fn transform(
        &self,
    ) -> Option<&'static algraf_semantics::registry::transforms::Transform> {
        use algraf_semantics::registry::transforms::{transform, Role};
        let def = transform(&self.name)?;
        match def.role {
            Role::Derive(_) if self.derive => Some(def),
            Role::Nested { .. } if self.split => Some(def),
            _ => None,
        }
    }
}
