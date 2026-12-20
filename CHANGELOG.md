# Changelog

## [0.2.0](https://github.com/chaotic-ground/mobun/compare/v0.1.0...v0.2.0) (2026-12-20)


### Features

* add --target and drop &lt;const&gt; for older runtimes ([#35](https://github.com/chaotic-ground/mobun/issues/35)) ([1a37937](https://github.com/chaotic-ground/mobun/commit/1a379373b4aa954d6e5b080bb3aeb1103cdc723e))
* add --unify to merge compatible package versions ([#45](https://github.com/chaotic-ground/mobun/issues/45)) ([212fe37](https://github.com/chaotic-ground/mobun/commit/212fe3778fa10ef48580df320292e602085c0879))
* add a luau target ([#57](https://github.com/chaotic-ground/mobun/issues/57)) ([d419323](https://github.com/chaotic-ground/mobun/commit/d4193234dfdd1ed3ced10a7f25614189cbc6d979))
* bundle dependencies from the Lux install tree ([#32](https://github.com/chaotic-ground/mobun/issues/32)) ([ca17b10](https://github.com/chaotic-ground/mobun/commit/ca17b105c4c1771e5d960d68130f444414c0bf6a))
* bundle each version a package depends on ([#33](https://github.com/chaotic-ground/mobun/issues/33)) ([c6e05f9](https://github.com/chaotic-ground/mobun/commit/c6e05f942c54c59888d87cad79aa3d4ed622e0a5))
* bundle Luau modules ([#47](https://github.com/chaotic-ground/mobun/issues/47)) ([85a5b05](https://github.com/chaotic-ground/mobun/commit/85a5b05e80c1a81d0faf2fa92a5aef4226b189b2))
* bundle modules listed in include for computed requires ([#43](https://github.com/chaotic-ground/mobun/issues/43)) ([7c4686d](https://github.com/chaotic-ground/mobun/commit/7c4686dee147134e18ea142eff84ab5e1521dcbc))
* find a Lux project's Lua modules ([#29](https://github.com/chaotic-ground/mobun/issues/29)) ([f1101fb](https://github.com/chaotic-ground/mobun/commit/f1101fbaa7a58a5ada2553dbdfffab0bf7d8a9ce))
* follow static requires from the entry module ([#30](https://github.com/chaotic-ground/mobun/issues/30)) ([ed81999](https://github.com/chaotic-ground/mobun/commit/ed81999b8ee56fbd32a87cfcf543b5841b971289))
* install dependencies before bundling ([#34](https://github.com/chaotic-ground/mobun/issues/34)) ([cb28a78](https://github.com/chaotic-ground/mobun/commit/cb28a7835adf4789c87bafedad4b2f5ef8b6973d))
* keep requires inside the bundle on hosts without require ([#48](https://github.com/chaotic-ground/mobun/issues/48)) ([7d691fc](https://github.com/chaotic-ground/mobun/commit/7d691fc5dae7d760d8d2eafe6e1675c4642b976e))
* lower &lt;close&gt; variables for targets before Lua 5.4 ([#50](https://github.com/chaotic-ground/mobun/issues/50)) ([d68e9d2](https://github.com/chaotic-ground/mobun/commit/d68e9d29770febc55e2cec9be034721709e5fe01))
* lower break, goto and repeat bodies across &lt;close&gt; variables ([#56](https://github.com/chaotic-ground/mobun/issues/56)) ([0a71f04](https://github.com/chaotic-ground/mobun/commit/0a71f04866bca439ecdfd3ddc8c969377d932029))
* lower goto continue for Lua 5.1 ([#46](https://github.com/chaotic-ground/mobun/issues/46)) ([3c40286](https://github.com/chaotic-ground/mobun/commit/3c402865b25863d74445e80531b80c6521fe42c8))
* polyfill Lua 5.3 integer functions and Lua 5.4 warn and coroutine.close ([#53](https://github.com/chaotic-ground/mobun/issues/53)) ([d748534](https://github.com/chaotic-ground/mobun/commit/d748534c483279e80e0dddae0cff7523b56f8225))
* polyfill string.pack, string.unpack and string.packsize ([#54](https://github.com/chaotic-ground/mobun/issues/54)) ([14848fe](https://github.com/chaotic-ground/mobun/commit/14848fef67c6a3a90cbd24281c5c69c513f71186))
* polyfill table and core functions from Lua 5.2 and 5.3 ([#51](https://github.com/chaotic-ground/mobun/issues/51)) ([5d3cf03](https://github.com/chaotic-ground/mobun/commit/5d3cf03aa9beb579254f0c90cfc0de664ec807b1))
* polyfill the utf8 library ([#52](https://github.com/chaotic-ground/mobun/issues/52)) ([5102734](https://github.com/chaotic-ground/mobun/commit/510273497493573e6eacfd8eff67803abaf3a6c7))
* rewrite // and bitwise operators for older runtimes ([#37](https://github.com/chaotic-ground/mobun/issues/37)) ([22944eb](https://github.com/chaotic-ground/mobun/commit/22944eb6bf56205d6605301c665e1fa832644299))
* rewrite string escapes older runtimes lack ([#36](https://github.com/chaotic-ground/mobun/issues/36)) ([55cf3fa](https://github.com/chaotic-ground/mobun/commit/55cf3fa9e6a15e3c06cfedb8eabb9292885baffa))
* scaffold the mobun crate ([22a90d7](https://github.com/chaotic-ground/mobun/commit/22a90d78e551639268947f5bc37a4e46c01cfeac))
* scaffold the mobun crate ([351efcf](https://github.com/chaotic-ground/mobun/commit/351efcf19485ecd789f97e3da9120ea9f59977a1))
* shim functions newer runtimes removed ([#49](https://github.com/chaotic-ground/mobun/issues/49)) ([2e6eabc](https://github.com/chaotic-ground/mobun/commit/2e6eabcd954f0b1ba4ec16290cbd97551d7bcc85))
* take runtime profiles as --target ([#44](https://github.com/chaotic-ground/mobun/issues/44)) ([aacbfbe](https://github.com/chaotic-ground/mobun/commit/aacbfbefcc8c52fa3957975284248a16f54f476b))
* write the bundle and add the build command ([#31](https://github.com/chaotic-ground/mobun/issues/31)) ([7632d44](https://github.com/chaotic-ground/mobun/commit/7632d44037523f78af18336690e0d93295d76565))


### Bugfixes

* create the output directory and name the file in I/O errors ([#58](https://github.com/chaotic-ground/mobun/issues/58)) ([eadb9c3](https://github.com/chaotic-ground/mobun/commit/eadb9c30797d60457aaab05c823e3896963d10b0))
* keep fields modules set on standard libraries under Luau ([#63](https://github.com/chaotic-ground/mobun/issues/63)) ([397e7a5](https://github.com/chaotic-ground/mobun/commit/397e7a576ad026077c919ea36e1795e788bf6e5e))
