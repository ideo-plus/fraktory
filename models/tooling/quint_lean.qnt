// Reference model for `crates/fraktory-tool-decision/src/quint_lean`.
// Models definition mode classification, invariant selection, local let bindings,
// state-argument and action-call checking, tuple/record support, and ITF invariant checks.
module quint_lean {
  pure val QUALIFIERS: Set[str] = Set(
    "pureval",
    "puredef",
    "val",
    "def",
    "action",
    "nondet",
    "temporal",
    "run",
    "unknown",
  )
  pure val MODES: Set[str] = Set("Pure", "Read", "Step", "Init")
  pure val LENS: Set[int] = Set(0, 1, 2, 3)
  pure val MATCHES: Set[int] = Set(0, 1, 2)

  pure def evalDefinitionMode(qualifier: str, inInit: bool, inStep: bool): str =
    if (qualifier == "pureval" or qualifier == "puredef") "Pure"
    else if (qualifier == "val" or qualifier == "def") "Read"
    else if (qualifier == "action") (
      if (inInit and not(inStep)) "Init"
      else if (not(inInit) and inStep) "Step"
      else "UnsupportedSharedAction"
    )
    else if (qualifier == "temporal") "UnsupportedTemporal"
    else if (qualifier == "run") "UnsupportedRun"
    else "UnsupportedQualifier"

  pure def evalModeAccepted(verdict: str): bool =
    verdict == "Pure" or verdict == "Read" or verdict == "Init" or verdict == "Step"

  pure def evalIsInvariant(inMain: bool, qualifier: str, isBool: bool): bool =
    inMain and qualifier == "val" and isBool

  pure def evalLetBinding(qualifier: str, inAction: bool): str =
    if (qualifier == "val" or qualifier == "pureval") "BindVal"
    else if (qualifier == "nondet") (if (inAction) "BindNondet" else "UnsupportedNondetOutsideAction")
    else "UnsupportedLetOperator"

  pure def evalLetSupported(verdict: str): bool =
    verdict == "BindVal" or verdict == "BindNondet"

  pure def evalVarAccess(caller: str): str =
    if (caller == "Read" or caller == "Step") "PassCurrentState"
    else if (caller == "Pure") "ForbiddenReadInPure"
    else "ForbiddenReadInInit"

  pure def evalStateArg(callee: str, caller: str): str =
    if (callee == "Read") evalVarAccess(caller)
    else if (callee == "Step" or callee == "Init") "ForbiddenActionAsExpr"
    else "NoState"

  pure def evalStateArgAllowed(verdict: str): bool =
    verdict == "NoState" or verdict == "PassCurrentState"

  pure def evalActionCall(callee: str, caller: str): str =
    if (callee == "Step" and caller == "Step") "PassCurrentAndNext"
    else if (callee == "Init" and caller == "Init") "PassNextOnly"
    else "ForbiddenMixedAction"

  pure def evalActionCallAllowed(verdict: str): bool =
    verdict == "PassCurrentAndNext" or verdict == "PassNextOnly"

  pure def evalTupleArity(len: int): str =
    if (len == 0) "Unit"
    else if (len == 1) "UnsupportedSingleton"
    else "Product"

  pure def evalTupleSupported(verdict: str): bool =
    verdict == "Unit" or verdict == "Product"

  pure def evalItemIndexValid(index: int, memberCount: int): bool =
    index >= 1 and index <= memberCount

  pure def evalRecordMatch(count: int): str =
    if (count == 0) "Undeclared"
    else if (count == 1) "Unique"
    else "Ambiguous"

  pure def evalItfInvariant(
    hasNext: bool,
    recorderPresent: bool,
    recorderValue: bool,
    holdAtEnd: bool,
  ): str =
    if (hasNext) (
      if (not(recorderPresent)) "MissingRecorder"
      else if (recorderValue) "ExpectTrue"
      else "ExpectFalse"
    )
    else if (holdAtEnd) "ExpectTrue"
    else "SkipLastState"

  pure def evalItfEmitsCheck(verdict: str): bool =
    verdict == "ExpectTrue" or verdict == "ExpectFalse"

  var checked_mode: bool
  var def_qualifier: str
  var def_in_init: bool
  var def_in_step: bool
  var def_in_main: bool
  var def_is_bool: bool
  var mode_verdict: str
  var mode_is_accepted: bool
  var is_invariant: bool

  var checked_let: bool
  var let_qualifier: str
  var let_in_action: bool
  var let_verdict: str
  var let_is_supported: bool

  var checked_call: bool
  var callee_mode: str
  var caller_mode: str
  var var_verdict: str
  var state_arg_verdict: str
  var state_arg_allowed: bool
  var action_call_verdict: str
  var action_call_allowed: bool

  var checked_shape: bool
  var tuple_len: int
  var item_index: int
  var record_matches: int
  var tuple_verdict: str
  var tuple_is_supported: bool
  var item_index_valid: bool
  var record_verdict: str
  var record_is_unique: bool

  var checked_itf: bool
  var itf_has_next: bool
  var itf_recorder_present: bool
  var itf_recorder_value: bool
  var itf_hold_at_end: bool
  var itf_verdict: str
  var itf_emits_check: bool

  action init = all {
    checked_mode' = false,
    def_qualifier' = "pureval",
    def_in_init' = false,
    def_in_step' = false,
    def_in_main' = false,
    def_is_bool' = false,
    mode_verdict' = "",
    mode_is_accepted' = false,
    is_invariant' = false,
    checked_let' = false,
    let_qualifier' = "val",
    let_in_action' = false,
    let_verdict' = "",
    let_is_supported' = false,
    checked_call' = false,
    callee_mode' = "Pure",
    caller_mode' = "Pure",
    var_verdict' = "",
    state_arg_verdict' = "",
    state_arg_allowed' = false,
    action_call_verdict' = "",
    action_call_allowed' = false,
    checked_shape' = false,
    tuple_len' = 0,
    item_index' = 0,
    record_matches' = 0,
    tuple_verdict' = "",
    tuple_is_supported' = false,
    item_index_valid' = false,
    record_verdict' = "",
    record_is_unique' = false,
    checked_itf' = false,
    itf_has_next' = false,
    itf_recorder_present' = false,
    itf_recorder_value' = false,
    itf_hold_at_end' = false,
    itf_verdict' = "",
    itf_emits_check' = false,
  }

  action checkDefinitionMode = {
    nondet qualifier = QUALIFIERS.oneOf()
    nondet in_init = Set(false, true).oneOf()
    nondet in_step = Set(false, true).oneOf()
    nondet in_main = Set(false, true).oneOf()
    nondet is_bool = Set(false, true).oneOf()
    val verdict = evalDefinitionMode(qualifier, in_init, in_step)
    all {
      checked_mode' = true,
      def_qualifier' = qualifier,
      def_in_init' = in_init,
      def_in_step' = in_step,
      def_in_main' = in_main,
      def_is_bool' = is_bool,
      mode_verdict' = verdict,
      mode_is_accepted' = evalModeAccepted(verdict),
      is_invariant' = evalIsInvariant(in_main, qualifier, is_bool),
      checked_let' = checked_let,
      let_qualifier' = let_qualifier,
      let_in_action' = let_in_action,
      let_verdict' = let_verdict,
      let_is_supported' = let_is_supported,
      checked_call' = checked_call,
      callee_mode' = callee_mode,
      caller_mode' = caller_mode,
      var_verdict' = var_verdict,
      state_arg_verdict' = state_arg_verdict,
      state_arg_allowed' = state_arg_allowed,
      action_call_verdict' = action_call_verdict,
      action_call_allowed' = action_call_allowed,
      checked_shape' = checked_shape,
      tuple_len' = tuple_len,
      item_index' = item_index,
      record_matches' = record_matches,
      tuple_verdict' = tuple_verdict,
      tuple_is_supported' = tuple_is_supported,
      item_index_valid' = item_index_valid,
      record_verdict' = record_verdict,
      record_is_unique' = record_is_unique,
      checked_itf' = checked_itf,
      itf_has_next' = itf_has_next,
      itf_recorder_present' = itf_recorder_present,
      itf_recorder_value' = itf_recorder_value,
      itf_hold_at_end' = itf_hold_at_end,
      itf_verdict' = itf_verdict,
      itf_emits_check' = itf_emits_check,
    }
  }

  action checkLetBinding = {
    nondet qualifier = QUALIFIERS.oneOf()
    nondet in_action = Set(false, true).oneOf()
    val verdict = evalLetBinding(qualifier, in_action)
    all {
      checked_mode' = checked_mode,
      def_qualifier' = def_qualifier,
      def_in_init' = def_in_init,
      def_in_step' = def_in_step,
      def_in_main' = def_in_main,
      def_is_bool' = def_is_bool,
      mode_verdict' = mode_verdict,
      mode_is_accepted' = mode_is_accepted,
      is_invariant' = is_invariant,
      checked_let' = true,
      let_qualifier' = qualifier,
      let_in_action' = in_action,
      let_verdict' = verdict,
      let_is_supported' = evalLetSupported(verdict),
      checked_call' = checked_call,
      callee_mode' = callee_mode,
      caller_mode' = caller_mode,
      var_verdict' = var_verdict,
      state_arg_verdict' = state_arg_verdict,
      state_arg_allowed' = state_arg_allowed,
      action_call_verdict' = action_call_verdict,
      action_call_allowed' = action_call_allowed,
      checked_shape' = checked_shape,
      tuple_len' = tuple_len,
      item_index' = item_index,
      record_matches' = record_matches,
      tuple_verdict' = tuple_verdict,
      tuple_is_supported' = tuple_is_supported,
      item_index_valid' = item_index_valid,
      record_verdict' = record_verdict,
      record_is_unique' = record_is_unique,
      checked_itf' = checked_itf,
      itf_has_next' = itf_has_next,
      itf_recorder_present' = itf_recorder_present,
      itf_recorder_value' = itf_recorder_value,
      itf_hold_at_end' = itf_hold_at_end,
      itf_verdict' = itf_verdict,
      itf_emits_check' = itf_emits_check,
    }
  }

  action checkStateAndActionCall = {
    nondet callee = MODES.oneOf()
    nondet caller = MODES.oneOf()
    val v_verdict = evalVarAccess(caller)
    val s_verdict = evalStateArg(callee, caller)
    val a_verdict = evalActionCall(callee, caller)
    all {
      checked_mode' = checked_mode,
      def_qualifier' = def_qualifier,
      def_in_init' = def_in_init,
      def_in_step' = def_in_step,
      def_in_main' = def_in_main,
      def_is_bool' = def_is_bool,
      mode_verdict' = mode_verdict,
      mode_is_accepted' = mode_is_accepted,
      is_invariant' = is_invariant,
      checked_let' = checked_let,
      let_qualifier' = let_qualifier,
      let_in_action' = let_in_action,
      let_verdict' = let_verdict,
      let_is_supported' = let_is_supported,
      checked_call' = true,
      callee_mode' = callee,
      caller_mode' = caller,
      var_verdict' = v_verdict,
      state_arg_verdict' = s_verdict,
      state_arg_allowed' = evalStateArgAllowed(s_verdict),
      action_call_verdict' = a_verdict,
      action_call_allowed' = evalActionCallAllowed(a_verdict),
      checked_shape' = checked_shape,
      tuple_len' = tuple_len,
      item_index' = item_index,
      record_matches' = record_matches,
      tuple_verdict' = tuple_verdict,
      tuple_is_supported' = tuple_is_supported,
      item_index_valid' = item_index_valid,
      record_verdict' = record_verdict,
      record_is_unique' = record_is_unique,
      checked_itf' = checked_itf,
      itf_has_next' = itf_has_next,
      itf_recorder_present' = itf_recorder_present,
      itf_recorder_value' = itf_recorder_value,
      itf_hold_at_end' = itf_hold_at_end,
      itf_verdict' = itf_verdict,
      itf_emits_check' = itf_emits_check,
    }
  }

  action checkTupleAndRecord = {
    nondet len = LENS.oneOf()
    nondet idx = LENS.oneOf()
    nondet matches_count = MATCHES.oneOf()
    val t_verdict = evalTupleArity(len)
    val r_verdict = evalRecordMatch(matches_count)
    all {
      checked_mode' = checked_mode,
      def_qualifier' = def_qualifier,
      def_in_init' = def_in_init,
      def_in_step' = def_in_step,
      def_in_main' = def_in_main,
      def_is_bool' = def_is_bool,
      mode_verdict' = mode_verdict,
      mode_is_accepted' = mode_is_accepted,
      is_invariant' = is_invariant,
      checked_let' = checked_let,
      let_qualifier' = let_qualifier,
      let_in_action' = let_in_action,
      let_verdict' = let_verdict,
      let_is_supported' = let_is_supported,
      checked_call' = checked_call,
      callee_mode' = callee_mode,
      caller_mode' = caller_mode,
      var_verdict' = var_verdict,
      state_arg_verdict' = state_arg_verdict,
      state_arg_allowed' = state_arg_allowed,
      action_call_verdict' = action_call_verdict,
      action_call_allowed' = action_call_allowed,
      checked_shape' = true,
      tuple_len' = len,
      item_index' = idx,
      record_matches' = matches_count,
      tuple_verdict' = t_verdict,
      tuple_is_supported' = evalTupleSupported(t_verdict),
      item_index_valid' = evalItemIndexValid(idx, len),
      record_verdict' = r_verdict,
      record_is_unique' = r_verdict == "Unique",
      checked_itf' = checked_itf,
      itf_has_next' = itf_has_next,
      itf_recorder_present' = itf_recorder_present,
      itf_recorder_value' = itf_recorder_value,
      itf_hold_at_end' = itf_hold_at_end,
      itf_verdict' = itf_verdict,
      itf_emits_check' = itf_emits_check,
    }
  }

  action checkItfInvariant = {
    nondet has_next = Set(false, true).oneOf()
    nondet recorder_present = Set(false, true).oneOf()
    nondet recorder_value = Set(false, true).oneOf()
    nondet hold_at_end = Set(false, true).oneOf()
    val verdict = evalItfInvariant(has_next, recorder_present, recorder_value, hold_at_end)
    all {
      checked_mode' = checked_mode,
      def_qualifier' = def_qualifier,
      def_in_init' = def_in_init,
      def_in_step' = def_in_step,
      def_in_main' = def_in_main,
      def_is_bool' = def_is_bool,
      mode_verdict' = mode_verdict,
      mode_is_accepted' = mode_is_accepted,
      is_invariant' = is_invariant,
      checked_let' = checked_let,
      let_qualifier' = let_qualifier,
      let_in_action' = let_in_action,
      let_verdict' = let_verdict,
      let_is_supported' = let_is_supported,
      checked_call' = checked_call,
      callee_mode' = callee_mode,
      caller_mode' = caller_mode,
      var_verdict' = var_verdict,
      state_arg_verdict' = state_arg_verdict,
      state_arg_allowed' = state_arg_allowed,
      action_call_verdict' = action_call_verdict,
      action_call_allowed' = action_call_allowed,
      checked_shape' = checked_shape,
      tuple_len' = tuple_len,
      item_index' = item_index,
      record_matches' = record_matches,
      tuple_verdict' = tuple_verdict,
      tuple_is_supported' = tuple_is_supported,
      item_index_valid' = item_index_valid,
      record_verdict' = record_verdict,
      record_is_unique' = record_is_unique,
      checked_itf' = true,
      itf_has_next' = has_next,
      itf_recorder_present' = recorder_present,
      itf_recorder_value' = recorder_value,
      itf_hold_at_end' = hold_at_end,
      itf_verdict' = verdict,
      itf_emits_check' = evalItfEmitsCheck(verdict),
    }
  }

  action step = any {
    checkDefinitionMode,
    checkLetBinding,
    checkStateAndActionCall,
    checkTupleAndRecord,
    checkItfInvariant,
  }

  val sharedActionRejected =
    checked_mode and def_qualifier == "action" implies (
      mode_is_accepted iff (def_in_init != def_in_step)
    )

  val invariantOnlyMainBoolVal =
    checked_mode implies (
      is_invariant iff (def_in_main and def_qualifier == "val" and def_is_bool)
    )

  val nondetAllowedOnlyInAction =
    checked_let and let_qualifier == "nondet" implies (
      let_is_supported iff let_in_action
    )

  val pureAndInitCannotReadState =
    checked_call implies (
      state_arg_allowed iff (
        callee_mode == "Pure"
        or (callee_mode == "Read" and (caller_mode == "Read" or caller_mode == "Step"))
      )
    )

  val actionCallRequiresMatchingActionMode =
    checked_call implies (
      action_call_allowed iff (
        (callee_mode == "Step" and caller_mode == "Step")
        or (callee_mode == "Init" and caller_mode == "Init")
      )
    )

  val singletonTupleUnsupported =
    checked_shape implies (
      tuple_is_supported iff (tuple_len != 1)
    )

  val recordUniqueIffSingleMatch =
    checked_shape implies (
      record_is_unique iff (record_matches == 1)
    )

  val itfMissingRecorderNeverEmits =
    checked_itf implies (
      itf_emits_check iff (
        (itf_has_next and itf_recorder_present)
        or (not(itf_has_next) and itf_hold_at_end)
      )
    )

  val quintLeanInvariant = all {
    sharedActionRejected,
    invariantOnlyMainBoolVal,
    nondetAllowedOnlyInAction,
    pureAndInitCannotReadState,
    actionCallRequiresMatchingActionMode,
    singletonTupleUnsupported,
    recordUniqueIffSingleMatch,
    itfMissingRecorderNeverEmits,
  }
}
