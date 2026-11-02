# Algorithm principle for solving the 2D (normal) scrabble

For all the example below, we will assume the following dictionnary:

ABAC
BAC
BADE
BEC
CAB
ABC
AA
AB

and we will assume that we have infinite number of A,B,C,D or E

## Step by Step description

### Starting point 

Let's consider this simple example, using a 5*5 grid and the words defined above.

+ + + A +
+ A B A C
+ A A + +
+ + C + +
+ + + + +

What happen when we want to find which words I can put 

I'll maybe start by iterating over all horizontal lines

+ + + A + --> I can do ABAC, AA, BAC ...
... (and so on)

We can repeat the same operation for vertical lines

+ + + + + --> I can do ABAC, BAC, BADE, BEC ... (any word fitting my letters)
+ A A + + --> No word possibles
... (and so on)

But then we note that because of the 2 dimensions, all words are not actually playable

for instance, for line 0, we can't do BAC, as BBAC on vertical don't exist 

Thus, before this line per line analysis, we need to do a 'one letter placing investigation'.

### One letter placing investigation

For each line and column, we need to check wich letter from the availables ones can be placed.

for instance, on first line : + + + A + --> We can place letter A or B after A, and A before A

and we end up with a representation like this:

+ + (A) A (A|B)

Once we did it for all lines and columns, we can then see which 'anchor' can be placed.

We end up with two grids like this, the first for horizontal anchors, and the second for vertical anchors:

#### horizontal anchors (to form vertical words)

+ +  (A) A (A|B)
! A   B  A C
! A   A  ! +
+ !   C  ! +
+ +   +  + +

#### vertical anchors (to form horizontal words)

+ !  (A) A !
+ A   B  A C
+ A   A  ! !
+ !   C  + +
+ +   !  + +

we placed '!' in places where no letters are playable.

### From one letter investigation to full resolution

From the precedent analysis, we can conclude what are the possibilies. 

We can either play 'A' at position (0,2); or play 'A' or 'B' at position (0,4).

Let's try 'A' at position (0,2) : this both a vertical and horizontal position, so we need to find words fitting the line '+ + A A +', and words fitting the line 'A B A C +'. As we have no fitting words for both cases, then the only thing we can play is 'A' alone.

Maybe we will have better results with the 'A' or 'B' at position (0,4). This an horizontal anchor, meaning we can only form vertical word. We have to find a fit for either 'A C + + +', or 'B C + + +'. Infortunatly there are no playable word here, and 'AC' or 'BC' are not word themselves, so we can't play anything. 

Thus the only thing we can do is placing an 'A' at position (0,2).

### Note for jokers

A joker can be any letter, so it behave differently from other letters. If the player got one or more jokers, this is equivalent to have all letters available for the one letter investigation, but once played, it behave like a normal letter.



