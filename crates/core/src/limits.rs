//! Resource bounds applied to every untrusted interface.

/// Hard limits enforced while compiling and running an interface.
///
/// The defaults suit an interface shown inline in a conversation. Hosts may
/// lower any of them; raising them is a deliberate host decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Bytes of source text or canonical JSON.
    pub source_bytes: usize,
    /// Bytes in one string literal, and characters accepted by a text input.
    pub string_bytes: usize,
    /// Bytes in one string produced while evaluating.
    pub computed_string_bytes: usize,
    /// Scalars in one list literal, counting nested rows.
    pub list_items: usize,
    /// Components in the view.
    pub nodes: usize,
    /// Nesting of components in the view.
    pub view_depth: usize,
    /// Operators, calls and operands in one expression.
    pub expression_nodes: usize,
    /// Nesting of one expression.
    pub expression_depth: usize,
    /// State variables plus computed values.
    pub names: usize,
    /// Declared actions.
    pub actions: usize,
    /// Statements in one action.
    pub statements: usize,
    /// Work units for one full evaluation pass.
    pub evaluation_steps: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            source_bytes: 256 * 1024,
            string_bytes: 8 * 1024,
            computed_string_bytes: 64 * 1024,
            list_items: 10_000,
            nodes: 2_000,
            view_depth: 32,
            expression_nodes: 256,
            expression_depth: 32,
            names: 256,
            actions: 128,
            statements: 64,
            evaluation_steps: 200_000,
        }
    }
}

impl Limits {
    /// JSON nesting needed for any document that satisfies these limits: two
    /// levels per component, two per expression level, plus fixed envelopes.
    pub(crate) fn json_depth(&self) -> usize {
        self.view_depth * 2 + self.expression_depth * 2 + 16
    }
}
