// Loads the native module built by `rust-anything build`.
const native = require('./core_code_tokens_rs.node')

// The driver returns JSON text itself, as `runGraphScript` does: results pass through as they are.
module.exports = {
  runCodeTokensScript: script => native.runCodeTokensScript(script)
}
