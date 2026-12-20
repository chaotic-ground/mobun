-- The host has no `require`, or the target keeps every module inside the bundle.
local function __mobun_host_require(name)
  error("module '" .. name .. "' not found in the bundle", 3)
end
local __mobun_package_loaded = {}
