#include <stdio.h>
#define MAX_SIZE 10
// example
int main(void)
{
    int value = 0;
    for (int i = 0; i < MAX_SIZE; i++)
    {
        value += i;
    }
    printf("%d\n", value);
    return 0;
}
