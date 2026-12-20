-- selene: allow(deprecated)
local __mobun_table_foreachi = table.foreachi
  or function(t, f)
    for i = 1, #t do
      local result = f(i, t[i])
      if result ~= nil then
        return result
      end
    end
  end
