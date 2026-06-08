use crate::base::Id;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A stack (container, clip, id, layout) underflowed — pop on empty stack.
    #[error("Stack underflow: {0}")]
    StackUnderflow(&'static str),

    /// A stack overflowed beyond its fixed capacity.
    #[error("Stack overflow: {0}")]
    StackOverflow(&'static str),

    /// The container pool is exhausted (too many containers created in one frame).
    #[error("Container pool exhausted")]
    ContainerPoolExhausted,

    /// The tree-node pool is exhausted (too many tree-nodes created in one frame).
    #[error("TreeNode pool exhausted")]
    TreeNodePoolExhausted,

    /// The command list buffer overflowed (too many draw commands in one frame).
    #[error("Command list overflow")]
    CommandListOverflow,

    /// Container with the given id was not found.
    #[error("Container not found for id {0}")]
    ContainerNotFound(Id),

    /// A required callback (text_width, text_height) was not set.
    #[error("Missing callback: {0}")]
    MissingCallback(&'static str),

    /// Format error when parsing a number from the edit buffer.
    #[error("Failed to parse number from edit buffer")]
    NumberParseError,

    /// A stack was not empty at `end()` — indicates unbalanced push/pop calls.
    #[error("Stack not empty at end: {name}, {remaining} item(s) remaining")]
    StackNotEmpty { name: &'static str, remaining: usize },

    /// Root container is missing its head jump-command index.
    #[error("Root container has no head index")]
    MissingHeadIndex,

    /// Root container is missing its tail jump-command index.
    #[error("Root container has no tail index")]
    MissingTailIndex,

    /// Too many widths passed to `layout_row`.
    #[error("Too many widths for layout row")]
    TooManyWidths,
}

pub type Result<T> = std::result::Result<T, Error>;
