# Algorithm principle for solving the 2D (normal) scrabble

## Step by Step description

### Starting point 

Let's consider this simple example

+ + + I +
+ H A L +
+ A H + +
+ + + + +
+ + + + +

What happen when we want to find which words I can put 

I'll maybe start by iterating over all horizontal lines

+ + + I + --> I can do IL, LIT ...
... (and so on)

We can repeat the same operation for vertical lines

+ + + + + --> I can do IL, LE, LA, LIT, JE, TU ... (any word fitting my letters)
+ H A + + --> HAL, HAT, ...
... (and so on)

But then we note that because of the 2 dimensions, all words are not actually playable

for instance, for line 1, we can't do LIT, as LAH on vertical don't exist 

Thus, before this line per line analysis, we need to do a 'one letter placing investigation'.

### One letter placing investigation

For each line and column, we need to check wich letter from the availables ones can be placed.

for instance, on first line : + + + I + --> We can place letter L  after I 

Once we did it for all lines and columns, we can then see which 'anchor' can be placed.

for instance, here L is not a valid anchor as LAH does not exist 

We end up with a grid like this (non exhaustive) :

+  !  ! I (L | T)
!  H  A L (O)
!  A  H !  +
+ (L) ! +  +
+  +  + +  +

we placed '!' in places where no letters are playable.

### From one letter investigation to full resolution

From the precedent analysis, we can conclude what are the possibilies. 
Here, we can either play the 'L' on bottom left, 'L' or 'T' on top right,or 'O' on top right one step behind.

The easiest case is if we play 'L' on bottom left : we have an available space on the left of 'L', so we could either play simply play 'L' here or find any word of 2 letters ending with 'L' fitting our available letters (For instance 'IL')

Also on the bottom left, we could prefer to go on the vertical, then we need a word starting with 'HAL' with one letter left.

The top right case if quite more interesting :

- we can either play 'L' or 'T' alone
- or we can find a word starting with 'LO' or 'TO' that can be 5 unit long thanks to the available space below. For instance, we could play 'TOTO' (assuming we have these letters available)

And then we are explored all possible words, and we just have to compute their associated scores (in the board) and we are done !

## Summary

We saw how to simply find all possible play on a scrabble board taking benefits of the constrained nature of this game.

- For each line, for each column, we find adjacent positions (in '++AB+C++', adjacent positions are at index 1,4, and 6 starting from 0), then try to place letters (in the previous example, we would first try to fill '+AB'. This can be very efficient with a **sorted dictionnary** and a **dichotomic** approach)
- We perform the consistency check between lines and columns, to have letters that are actually placable
- For each 'playable' position, find the free space, and then find possible words given this free space (this should be done by an 'all in one' function, which would a loop with smaller function called inside. for each playable position, eg a set of letter that should be on a given order, we see if this set is in the word, if true we try to place our remaining letters, and if the word is good we store it inside an 'OK word' Vec)
- We compute points for each retained words, and sort them by score.

### Note for jokers

A joker can be any letter, thus, when the player have one or several jokers, it means for the 'one letter investigation', we need to assume the player can place any letter he wants. Once placed, joker should be considered as a fixed letter, but with an associated score of 0.




