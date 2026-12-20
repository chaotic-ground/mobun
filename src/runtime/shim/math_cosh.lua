local __mobun_math_cosh = math.cosh or function(x)
  return (math.exp(x) + math.exp(-x)) / 2
end
