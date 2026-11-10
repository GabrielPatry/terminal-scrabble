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

So from the one-letter investigation alone, the only thing we can do is placing an 'A' at position (0,2).

The full resolution however also finds the plays that connect through a tile
they incorporate rather than through a one-letter anchor: the empty cell (3,3)
sits right next to the 'C' of the fourth line, so a word placed there must
continue over that 'C'. 'CAB' fits: 'A' at (3,3) and 'B' at (3,4) complete it
(the cross word through the 'A' is 'AA', the 'B' forms no cross word).
Symmetrically, 'CAB' goes down the last column over the 'C' at (1,4).

### Note for jokers

A joker can be any letter, so it behave differently from other letters. If the player got one or more jokers, this is equivalent to have all letters available for the one letter investigation, but once played, it behave like a normal letter.

## Implementation

Reminder : our dictionnary is the following :

ABAC
BAC
BADE
BEC
CAB
ABC
AA
AB

We will transform this into a representation allowing to check if a word exist with a constant time (O(1)).
First we sort the dictionnary :

AA 
AB
ABAC 
ABC 
BAC
BADE 
BEC 
CAB

We can define a first Dictionnary (or HashMap), storing the boolean value telling if there are some words with this letter at the first place.

map_0 = {
'A':true,
'B':true,
'C':true,
'D':false,
'E':false
}

ok, this is the principle, but actually we would like to know which letters are coming next. so instead of a boolean, maybe we can go with an HashMap or None type. and put hashmaps one in the other, ending up like this :

full_map = {
'A':{'A':{'A':null,'B':null,'C':null,'D':null,'E':null},'B':{'A':{'A':null,'B':null,'C':{'A':null,'B':null,'C':null,'D':null,'E':null},'D':null,'E':null},'B':null,'C':null,'D':null,'E':null}},
'B':{... same idea than for 'A'},
'C':{... same idea than for 'A'},
'D':null, // these 2 are important as to ensure a word don't exist, at some point we will try to index a null value and handle the case.
'E':null,
}

To clearly understand what happend here,  we nested dictionnaries, to tell which letter can follow the other.

Important subtlety (correcting my first description): `full_map['A']['B']` being not null does NOT mean that 'AB' is a word. It only means that at least one word starts with 'AB' (here 'ABAC' and 'ABC'). As such, the nested dictionnaries only give us a prefix matcher with O(1) complexity per letter.

To also know if a sequence is a full word, we introduce an 'end of sequence' character : any special char that is not already used (let's note it '#'), and we include it in the possible letters. Then `full_map['A']['B']['#']` is not null if and only if 'AB' is a word. So :

- checking if a word exist = walking the nested dictionnaries letter by letter, then checking the '#' entry exists
- checking if a prefix exist = the same walk, only checking we never index a null

For instance 'ABAC' is a word as `full_map['A']['B']['A']['C']['#']` exists, while 'ABA' is not : there is no '#' entry in `full_map['A']['B']['A']`, even if `full_map['A']['B']['A']['C']` is not null. And 'ABB' does not exist at all as `full_map['A']['B']['B']` is null.

Of course we need to handle things properly to avoid trying to index null. This way to do it is however not the most memory efficient as we fill the ending hashmap. Maybe we could save space having a hashmap like object return null regardless of the key. In the described structure, we store NUM_WORDS * N_LETTERS keys.

From this structure, we can check if a word exists quite fast: one walk of
the nested maps per letter.

## Move generation (Appel & Jacobson)

The full resolution follows the classic algorithm of Appel & Jacobson,
"The world's fastest Scrabble program" (CACM 31(5), 1988), which the
one-letter investigation above prepares:

1. **cross-checks**: for every empty square, the set of letters forming a
   legal word in the perpendicular direction (the one-letter investigation
   above, stored as one bitmask per square and per direction). A square
   with no perpendicular neighbour allows any letter;
2. **anchors**: the empty squares adjacent to a tile. Every legal move
   covers at least one anchor — it must touch the tiles already on the
   board (the first move covers the center square instead);
3. **left parts**: for each anchor, the tiles immediately to its left are
   either the contiguous run already on the board, or a rack prefix placed
   on the non-anchor squares left of it (at most `limit` of them, one per
   such square);
4. **extend right**: from each left part, a pruned walk of the dictionary
   through the anchor: board tiles are consumed as is, rack tiles are
   placed within their cross-check set, and every whole word reached is a
   legal move. Each move is generated exactly once, at its own anchor.

Jokers behave as the blanks of the paper: any letter may be drawn from
them, scoring 0.




