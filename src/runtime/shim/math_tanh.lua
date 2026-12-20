local __mobun_math_tanh = math.tanh
  or function(x)
    if x > 20 then
      return 1.0
    elseif x < -20 then
      return -1.0
    end
    local a, b = math.exp(x), math.exp(-x)
    return (a - b) / (a + b)
  end
