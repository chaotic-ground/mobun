local strutil = require("strutil")
return function(text)
  return strutil.upper(text) .. "! " .. strutil.version
end
