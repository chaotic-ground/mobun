local greeting = require("greeting")
local shouty = require("shouty")
return shouty(greeting("lua")), require("string") == string
