use super::*;

impl Game<'_> {
    /// Client chat computed tab-completion suggestions for `input` over byte range `range`.
    pub(in crate::game) fn native_client_tab_completion(
        &self,
        input: &str,
        range: [usize; 2],
        suggestions: &mut Vec<Suggestion>,
    ) {
        self.fire_client_tab_completion(input, range, suggestions);
    }
}
