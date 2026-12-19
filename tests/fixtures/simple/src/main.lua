#!/usr/bin/env lua
local greet = require("greet")
local util = require "util"
return greet(util.upper("lua")), util.loads, ...
