//! The git seam: everything weeder knows about a repository, one function per
//! question. Every call is an argument array handed to `git`, never a shell
//! string, so a path or a ref that looks like a flag or a pipe is data.

mod diff;
mod history;
mod list;
mod merge;
mod object;
mod run;
mod setting;
mod worktree;

pub use diff::{diff_index, diff_range, diff_tree};
pub use history::{
    blame_line_times, commit_and_parents, commit_messages, current_branch, has_ref, head_moves,
    is_ancestor, is_published, merge_base, parents_of, paths_in_commits, resolve_ref,
    unpublished_boundary, EMPTY_TREE,
};
pub use list::{tracked_paths, tree_files, untracked_files};
pub use merge::{merge_heads, merged_tree};
pub use object::{file_at_base, file_at_ref, file_in_tree, files_at_ref, files_in_index, Blob};
pub use run::GitError;
pub use setting::{
    common_dir, config_get, config_set, config_unset, hooks_path, own_file, repository_root,
};
pub use worktree::{add_worktree, apply_commit, remove_worktree, Applied};
