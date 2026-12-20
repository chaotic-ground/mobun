local function __mobun_table_pack(...)
  local packed = { ... }
  packed.n = select("#", ...)
  return packed
end
local __mobun_table_unpack = unpack
