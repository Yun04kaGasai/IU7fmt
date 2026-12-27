#include <stddef.h>
#define MAX_SIZE 10
typedef struct point
{
    int x;
    int y;
} point_t;
enum code
{
    OK,
    ERROR
};
int func(const int *array, size_t length)
{
    int rc = OK;
    int vals[2] = {1, 2};
    point_t p = {.x = 1, .y = 2};
    if (length > 0)
        rc = array[0] + vals[1] + p.x;
    else
        rc = ERROR;
    switch (rc)
    {
        case OK:
            rc++;
            break;
        default:
            rc--;
            break;
    }
    return rc;
}
