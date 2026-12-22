// Loads the native module built by `rust-anything build`.
const native = require('./canvas_input_rs.node')
module.exports = native
