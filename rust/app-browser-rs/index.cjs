// Loads the native module built by `rust-anything build`.
const native = require('./app_browser_rs.node')
module.exports = native
