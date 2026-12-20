local __mobun_table_maxn = table.maxn
  or function(t)
    local max = 0
    for k in pairs(t) do
      if type(k) == "number" and k > max then
        max = k
      end
    end
    return max
  end
