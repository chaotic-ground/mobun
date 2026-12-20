-- selene: allow(deprecated)
local __mobun_table_getn = table.getn or function(t)
  return #t
end
