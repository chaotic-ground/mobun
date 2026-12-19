local util = require("util")
return function(name)
  return "hello, " .. name .. util.suffix
end
