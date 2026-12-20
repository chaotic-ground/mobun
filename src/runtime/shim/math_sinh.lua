local __mobun_math_sinh = math.sinh or function(x)
  return (math.exp(x) - math.exp(-x)) / 2
end
