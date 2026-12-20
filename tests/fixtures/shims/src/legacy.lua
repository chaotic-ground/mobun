module(..., package.seeall)

function greet(name)
  return "hello " .. string.lower(name)
end
