# Minolang

```minolang
import std/rulesets/tetrio
import std/piecesets/standard

@name = "Hachispin"
@description =
"""
Example long description using **markdown**.

This has multiple lines
"""
@creator = "Hachi"
@definition_author = "Kennan Hunter <contact@kennan.dev>"
@bag = offset 0

stage setup {
  objective t_spin_single

  board {
    ......Z...
    I....ZZ...
    I.JJJZTTT.
    ILLLJOOTSS
    IL...OOSS.
  }
}

stage t_spin_triple {
  after setup

  objective t_spin_triple

  board {
    ......Z...
    I....ZZ...
    I.JJJZTTT.
    ILLLJOOTSS
    IL...OOSS.
  }

}
```
