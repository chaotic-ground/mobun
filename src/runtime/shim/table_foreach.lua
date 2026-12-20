-- selene: allow(deprecated)
local __mobun_table_foreach = table.foreach
  or function(t, f)
    for k, v in pairs(t) do
      local result = f(k, v)
      if result ~= nil then
        return result
      end
    end
  end
