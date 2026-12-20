local strutil = require("strutil")
return function(name)
  return "hello, " .. strutil.upper(name) .. " " .. strutil.version
end
