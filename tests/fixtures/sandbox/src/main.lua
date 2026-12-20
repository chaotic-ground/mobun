local greet = require("greet")
local ok, err = pcall(require, "missing")
return greet, ok, err
