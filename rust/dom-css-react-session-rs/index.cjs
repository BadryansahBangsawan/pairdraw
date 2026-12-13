// Loads the native module built by `rust-anything build`. Arguments and results are strings, so
// no marker conversion is needed.
const native = require('./dom_css_react_session_rs.node')
module.exports = { runReactScript: (...args) => native.runReactScript(...args) }
