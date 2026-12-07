//! Where the generated Lean goes and what it is called.

use alloc::string::String;

/// The names the generated Lean files use.
///
/// The translation does not read files, so the caller says which `.qnt` file the IR came from and which Lean modules
/// hold the hand-written proofs and the proof check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
  /// The `.qnt` file the IR was compiled from, as the header of a generated file names it.
  pub source: String,
  /// The version of Quint that compiled the IR. A generated file records it, so a different version fails the
  /// comparison of the generated files.
  pub quint_version: String,
  /// The command that regenerates the files, as the header of a generated file names it.
  pub command: String,
  /// The Lean namespace of the model, such as `Quint.ValueRules`. The definitions go into `<namespace>.Gen`.
  pub namespace: String,
  /// The Lean module of the generated definitions.
  pub definitions_module: String,
  /// The Lean module of the hand-written proofs.
  pub proofs_module: String,
  /// The Lean module that defines the `#check_quint_proofs` command.
  pub checker_module: String,
}
